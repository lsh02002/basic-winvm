// Source-level debugger for synchronous Modern BASIC.
// A separate target process retains its real console and its own GUI.
use super::{Value, Vm};
use crate::chunk::{Chunk, Op};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_BREAKPOINTS: usize = 256;
const MAX_ROWS: usize = 512;
static SESSION_ID: AtomicU64 = AtomicU64::new(0);

pub(super) type Breakpoint = (PathBuf, usize);
type Row = (String, String, String);

fn io_error(e: io::Error) -> String {
    e.to_string()
}

// Complete messages are published by rename, not by overwriting a file
// another process might be reading.
fn publish(dir: &Path, name: &str, value: &str) -> Result<(), String> {
    let temp = dir.join(format!("{name}.tmp"));
    fs::write(&temp, value).map_err(io_error)?;
    fs::rename(&temp, dir.join(name)).map_err(io_error)
}

fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn field(s: &str, max: usize) -> String {
    s.chars()
        .take(max)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn location(chunk: &Chunk, ip: usize) -> Option<&(PathBuf, usize)> {
    let line = *chunk.lines.get(ip)? as usize;
    chunk.debug_origins.get(line.checked_sub(1)?)
}

fn debug_points(chunk: &Chunk) -> HashSet<usize> {
    let entries: HashSet<_> = chunk.functions.iter().map(|f| f.entry).collect();
    let mut points = entries.clone();
    for span in &chunk.statements {
        if let Ok(inst) = chunk.decode_at(span.start) {
            // A declaration emits an unconditional jump over the procedure.
            // Do not stop there when the main program merely passes it.
            if inst.op == Op::Jump && entries.contains(&inst.next) {
                continue;
            }
            points.insert(span.start);
        }
    }
    points.retain(|&ip| location(chunk, ip).is_some());
    points
}

fn validate(chunk: &Chunk, breakpoints: &[Breakpoint]) -> Result<HashSet<usize>, String> {
    if !chunk.modern {
        return Err("Debugger requires Modern BASIC".into());
    }
    if !chunk.async_slots.is_empty() {
        return Err("This debugger version does not support ASYNC FUNCTION".into());
    }
    let points = debug_points(chunk);
    if points.is_empty() {
        return Err("No executable source statements".into());
    }
    let mut found = HashSet::new();
    for bp in breakpoints {
        let mut matched = false;
        for &ip in &points {
            if location(chunk, ip) == Some(bp) {
                found.insert(ip);
                matched = true;
            }
        }
        if !matched {
            return Err(format!(
                "No executable statement at {}:{}",
                bp.0.display(),
                bp.1
            ));
        }
    }
    Ok(found)
}

fn load_breakpoints(dir: &Path) -> Result<Vec<Breakpoint>, String> {
    let text = fs::read_to_string(dir.join("breakpoints")).map_err(io_error)?;
    let mut result = Vec::new();
    for row in text.lines() {
        let (path, line) = row.rsplit_once('\t').ok_or("Invalid breakpoint")?;
        let path = fs::canonicalize(path).map_err(io_error)?;
        let line = line
            .parse::<usize>()
            .map_err(|_| "Invalid breakpoint line")?;
        if line == 0 || result.len() >= MAX_BREAKPOINTS {
            return Err("Invalid breakpoint list".into());
        }
        result.push((path, line));
    }
    Ok(result)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Entry,
    Continue,
    Into,
    Over(usize),
    Out(usize),
}

impl Mode {
    fn stops(self, depth: usize) -> bool {
        match self {
            Self::Entry | Self::Into => true,
            Self::Continue => false,
            Self::Over(previous) => depth <= previous,
            Self::Out(previous) => depth < previous,
        }
    }
}

pub(super) struct Debugger {
    dir: PathBuf,
    points: HashSet<usize>,
    breaks: HashSet<usize>,
    mode: Mode,
    serial: u64,
    last_poll: Instant,
    pause_requested: bool,
}

fn value_text(value: &Value) -> String {
    match value {
        Value::Text(s) => format!("\"{}\"", field(s, 256)),
        _ => field(&value.to_string(), 256),
    }
}

impl Debugger {
    fn new(dir: PathBuf, chunk: &Chunk, breakpoints: &[Breakpoint]) -> Result<Self, String> {
        Ok(Self {
            dir,
            points: debug_points(chunk),
            breaks: validate(chunk, breakpoints)?,
            mode: Mode::Entry,
            serial: 0,
            last_poll: Instant::now(),
            pause_requested: false,
        })
    }

    fn command(&self) -> Result<Option<String>, String> {
        let path = self.dir.join("command");
        if !self.dir.is_dir() {
            return Err("Debug session directory disappeared".into());
        }
        let command = read_optional(&path)?;
        if command.is_some() {
            fs::remove_file(path).map_err(io_error)?;
        }
        Ok(command)
    }

    fn state(
        &mut self,
        status: &str,
        file: &str,
        line: usize,
        reason: &str,
        rows: &[Row],
    ) -> Result<(), String> {
        self.serial += 1;
        let mut text = format!(
            "{}\t{}\t{}\t{}\t{}\n",
            self.serial,
            status,
            field(file, 4096),
            line,
            field(reason, 1024)
        );
        for (kind, name, value) in rows.iter().take(MAX_ROWS) {
            text.push_str(&format!(
                "{}\t{}\t{}\n",
                field(kind, 80),
                field(name, 256),
                field(value, 256)
            ));
        }
        publish(&self.dir, "state", &text)
    }

    fn snapshot(vm: &Vm) -> Vec<Row> {
        let mut rows = Vec::new();
        let function = |slot: usize| {
            vm.chunk
                .function_names
                .get(slot)
                .cloned()
                .unwrap_or_else(|| format!("#{slot}"))
        };
        // Reserve room for the call stack before listing variable slots.
        for (depth, frame) in vm.fn_stack.iter().enumerate().rev() {
            let site = location(&vm.chunk, frame.call_site)
                .map(|(p, line)| format!("{}:{line}", p.display()))
                .unwrap_or_default();
            rows.push((
                "Stack".into(),
                format!("{}: {}", depth + 1, function(frame.slot)),
                site,
            ));
        }
        rows.push(("Stack".into(), "0: Main".into(), String::new()));
        if let Some(frame) = vm.fn_stack.last() {
            for (i, value) in frame.args.iter().enumerate().take(192) {
                let name = vm
                    .chunk
                    .debug_local_names
                    .get(&frame.slot)
                    .and_then(|names| names.get(i))
                    .cloned()
                    .unwrap_or_else(|| format!("slot {i}"));
                if name.starts_with('@') {
                    continue;
                }
                rows.push(("Local".into(), name, value_text(value)));
            }
        }
        for (i, value) in vm.globals.iter().enumerate().take(MAX_ROWS) {
            if rows.len() >= MAX_ROWS {
                break;
            }
            let name = vm
                .chunk
                .debug_global_names
                .get(&i)
                .cloned()
                .unwrap_or_else(|| {
                    vm.chunk
                        .globals
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| format!("slot {i}"))
                });
            if name.starts_with('@') {
                continue;
            }
            rows.push(("Global".into(), name, value_text(value)));
        }
        rows
    }

    fn pause(&mut self, vm: &Vm, ip: usize, reason: &str) -> Result<(), String> {
        let (file, line) = location(&vm.chunk, ip)
            .map(|(p, n)| (p.to_string_lossy().into_owned(), *n))
            .unwrap_or_default();
        let depth = vm.fn_stack.len();
        self.pause_requested = false;
        self.state("Paused", &file, line, reason, &Self::snapshot(vm))?;
        loop {
            if let Some(command) = self.command()? {
                self.mode = match command.trim() {
                    "continue" => Mode::Continue,
                    "into" => Mode::Into,
                    "over" => Mode::Over(depth),
                    "out" if depth > 0 => Mode::Out(depth),
                    "out" => Mode::Continue,
                    "pause" => continue,
                    _ => return Err("Invalid debugger command".into()),
                };
                self.state("Running", &file, line, "", &[])?;
                return Ok(());
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    fn check_command(&mut self) -> Result<(), String> {
        if self.last_poll.elapsed() >= Duration::from_millis(30) {
            self.last_poll = Instant::now();
            if let Some(command) = self.command()? {
                if command.trim() == "pause" {
                    self.pause_requested = true;
                }
            }
        }
        Ok(())
    }

    fn before(&mut self, vm: &Vm, ip: usize, idle: bool) -> Result<(), String> {
        self.check_command()?;
        if idle {
            if self.pause_requested {
                self.pause(vm, ip, "Pause")?;
            }
        } else if self.points.contains(&ip) {
            // Each visit is a new execution, even when a loop returns to the
            // same bytecode address. No line-based de-duplication.
            let reason = if self.pause_requested {
                Some("Pause")
            } else if self.breaks.contains(&ip) {
                Some("Breakpoint")
            } else if self.mode.stops(vm.fn_stack.len()) {
                Some(if self.mode == Mode::Entry {
                    "Entry"
                } else {
                    "Step"
                })
            } else {
                None
            };
            if let Some(reason) = reason {
                self.pause(vm, ip, reason)?;
            }
        }
        Ok(())
    }
}

impl Vm {
    pub(super) fn debug_before(&mut self, ip: usize, idle: bool) -> Result<(), String> {
        if let Some(mut debugger) = self.debugger.take() {
            let result = debugger.before(self, ip, idle);
            self.debugger = Some(debugger);
            result?;
        }
        Ok(())
    }
}

// Entry point for the private CLI debug-target mode. No protocol shares stdin
// or stdout with BASIC INPUT/PRINT.
pub fn run_debug_target(path: &Path, dir: &Path) -> Result<(), String> {
    let prepared = (|| {
        let chunk = crate::compiler::compile_file(path)?;
        let breakpoints = load_breakpoints(dir)?;
        let debugger = Debugger::new(dir.to_owned(), &chunk, &breakpoints)?;
        Ok::<_, String>((chunk, debugger))
    })();
    let (chunk, debugger) = match prepared {
        Ok(pair) => pair,
        Err(error) => {
            publish(
                dir,
                "state",
                &format!("1\tError\t\t0\t{}\n", field(&error, 1024)),
            )?;
            return Err(error);
        }
    };
    let mut vm = Vm::new(&chunk);
    vm.debugger = Some(debugger);
    let result = vm.run(&mut io::stdout().lock());
    if let Some(mut debugger) = vm.debugger.take() {
        match &result {
            Ok(()) => debugger.state("Finished", "", 0, "Target stopped or exited", &[])?,
            Err(error) => {
                let (file, line) = vm
                    .last_error_line
                    .checked_sub(1)
                    .and_then(|n| vm.chunk.debug_origins.get(n as usize))
                    .map(|(p, n)| (p.to_string_lossy().into_owned(), *n))
                    .unwrap_or_default();
                debugger.state("Error", &file, line, error, &[])?;
            }
        }
    }
    result
}

pub(super) struct DebugClient {
    dir: PathBuf,
    child: Child,
    last: String,
    status: String,
    done: bool,
}

impl DebugClient {
    pub(super) fn start(path: &Path, breakpoints: &[Breakpoint]) -> Result<Self, String> {
        let path = fs::canonicalize(path).map_err(io_error)?;
        if breakpoints.len() > MAX_BREAKPOINTS {
            return Err("Too many breakpoints".into());
        }
        let chunk = crate::compiler::compile_file(&path)?;
        validate(&chunk, breakpoints)?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "bwvm-debug-{}-{nonce}-{}",
            std::process::id(),
            SESSION_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).map_err(io_error)?;
        let started = (|| {
            let mut text = String::new();
            for (file, line) in breakpoints {
                let p = file.to_str().ok_or("Invalid breakpoint path")?;
                if p.contains(['\t', '\r', '\n']) {
                    return Err("Invalid breakpoint path".into());
                }
                text.push_str(&format!("{p}\t{line}\n"));
            }
            fs::write(dir.join("breakpoints"), text).map_err(io_error)?;
            let mut command = Command::new(std::env::current_exe().map_err(io_error)?);
            command.arg("--debug-session").arg(&dir).arg(&path);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x10); // CREATE_NEW_CONSOLE
            }
            command.spawn().map_err(io_error)
        })();
        match started {
            Ok(child) => Ok(Self {
                dir,
                child,
                last: String::new(),
                status: "Starting".into(),
                done: false,
            }),
            Err(error) => {
                let _ = fs::remove_dir_all(&dir);
                Err(error)
            }
        }
    }

    pub(super) fn send(&mut self, command: &str) -> Result<(), String> {
        let command = command.to_ascii_lowercase();
        let allowed = match command.as_str() {
            "pause" => self.status == "Running",
            "continue" | "into" | "over" | "out" => self.status == "Paused",
            _ => false,
        };
        if !allowed || self.done {
            return Err("Command is not available in the current debug state".into());
        }
        if self.dir.join("command").exists() {
            return Err("Debugger command is still pending".into());
        }
        publish(&self.dir, "command", &command)?;
        self.status = if command == "pause" {
            "Pausing"
        } else {
            "Resuming"
        }
        .into();
        Ok(())
    }

    pub(super) fn poll(&mut self) -> Result<Option<Vec<Value>>, String> {
        if self.done {
            return Ok(None);
        }
        let exited = self.child.try_wait().map_err(io_error)?;
        let mut text = read_optional(&self.dir.join("state"))?.unwrap_or_default();
        if let Some(exit) = exited {
            // An externally closed console may not publish a terminal record.
            let terminal = text
                .lines()
                .next()
                .and_then(|line| line.split('\t').nth(1))
                .is_some_and(|s| s == "Finished" || s == "Error");
            if !terminal {
                text = format!(
                    "exit\t{}\t\t0\tTarget exited: {}\n",
                    if exit.success() { "Finished" } else { "Error" },
                    exit
                );
            }
        }
        if text.is_empty() || text == self.last {
            return Ok(None);
        }
        let mut lines = text.lines();
        let header: Vec<_> = lines
            .next()
            .ok_or("Missing debugger header")?
            .split('\t')
            .collect();
        if header.len() != 5 {
            return Err("Invalid debugger header".into());
        }
        let line = header[3]
            .parse::<usize>()
            .map_err(|_| "Invalid debugger line")?;
        let mut values = vec![
            Value::Text(header[1].into()),
            Value::Text(header[2].into()),
            Value::Number(line as f64),
            Value::Text(header[4].into()),
        ];
        for row in lines.take(MAX_ROWS) {
            let cells: Vec<_> = row.split('\t').collect();
            if cells.len() != 3 {
                return Err("Invalid debugger row".into());
            }
            values.extend(cells.into_iter().map(|s| Value::Text(s.into())));
        }
        self.status = header[1].into();
        self.done = matches!(header[1], "Finished" | "Error");
        self.last = text;
        Ok(Some(values))
    }
}

impl Drop for DebugClient {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn step_depth_rules() {
        assert!(Mode::Into.stops(3));
        assert!(!Mode::Over(1).stops(2));
        assert!(Mode::Over(1).stops(1));
        assert!(Mode::Over(1).stops(0));
        assert!(!Mode::Out(1).stops(1));
        assert!(Mode::Out(1).stops(0));
        assert!(!Mode::Continue.stops(0));
    }

    #[test]
    fn real_vm_pause_step_into_over_out() {
        let source = "Function Add(x As Integer) As Integer\nDim y As Integer = x + 1\nReturn y\nEnd Function\nDim n As Integer = Add(3)\nPrint n\n";
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("bwvm-debug-test-{}-{nonce}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(dir.clone());
        let target = dir.clone();
        let worker = thread::spawn(move || {
            let mut chunk = crate::compiler::compile(source).unwrap();
            chunk.debug_origins = (1..=6).map(|n| (PathBuf::from("main.bas"), n)).collect();
            let mut vm = Vm::new(&chunk);
            vm.debugger =
                Some(Debugger::new(target, &chunk, &[(PathBuf::from("main.bas"), 3)]).unwrap());
            let mut output = Vec::new();
            vm.run_with_input(&mut io::Cursor::new(Vec::<u8>::new()), &mut output)
                .unwrap();
            String::from_utf8(output).unwrap()
        });
        let wait_paused = |line: usize, after: u64| {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(text) = read_optional(&dir.join("state")).unwrap() {
                    let header: Vec<_> = text.lines().next().unwrap().split('\t').collect();
                    let serial: u64 = header[0].parse().unwrap();
                    if serial > after && header[1] == "Paused" {
                        assert_eq!(header[3].parse::<usize>().unwrap(), line);
                        break (serial, text);
                    }
                }
                assert!(Instant::now() < deadline, "Debugger did not pause");
                thread::sleep(Duration::from_millis(15));
            }
        };
        let (first, _) = wait_paused(5, 0);
        publish(&dir, "command", "into").unwrap();
        let (second, snapshot) = wait_paused(2, first);
        assert!(snapshot.contains("Local\tX\t3"));
        publish(&dir, "command", "over").unwrap();
        let (third, snapshot) = wait_paused(3, second);
        assert!(snapshot.contains("Local\tY\t4"));
        assert!(snapshot.contains("Breakpoint"));
        publish(&dir, "command", "out").unwrap();
        let (_, snapshot) = wait_paused(6, third);
        assert!(snapshot.contains("Global\tN\t4"));
        publish(&dir, "command", "continue").unwrap();
        assert!(worker.join().unwrap().contains('4'));
    }

    #[test]
    fn executable_points_and_module_source_locations() {
        let source = "Function Add(x As Integer) As Integer\nDim y As Integer = x + 1\nReturn y\nEnd Function\nDim n As Integer = Add(3)\nPrint n\n";
        let mut chunk = crate::compiler::compile(source).unwrap();
        chunk.debug_origins = (1..=6).map(|n| (PathBuf::from("main.bas"), n)).collect();
        assert!(validate(&chunk, &[(PathBuf::from("main.bas"), 2)]).is_ok());
        assert!(validate(&chunk, &[(PathBuf::from("main.bas"), 1)]).is_err());
        assert!(validate(&chunk, &[(PathBuf::from("other.bas"), 2)]).is_err());
        let slot = chunk.functions[0].slot;
        assert_eq!(
            chunk.debug_local_names[&slot],
            vec!["X".to_owned(), "Y".to_owned()]
        );
        assert_eq!(chunk.debug_global_names[&0], "N");
    }
}
