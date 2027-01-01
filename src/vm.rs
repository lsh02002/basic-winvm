use std::io::{ self, BufRead, Write };
use crate::chunk::{ Chunk, Op };
use std::time::Duration;
use crossterm::{
    event::{ self, Event, KeyCode, KeyEventKind, KeyModifiers },
    terminal::{ enable_raw_mode, disable_raw_mode },
};
use std::collections::VecDeque;
use std::io::IsTerminal;
use crossterm::event::KeyEvent;
use crate::value::{ Value, BasicType };
use crate::graphics::{ Graphics, PAGE_COUNT, PutMode, sprite_layout, TEXT_COLS, TEXT_ROWS };
use crate::fileio::{ FileTable, file_number };
use crate::music::PlayState;

const MEMORY_SIZE: usize = 1024 * 1024;
const DEFAULT_SEGMENT: u16 = 0x1000;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "Beep"]
    fn win_beep(frequency: u32, duration: u32) -> i32;
}

struct BasicArray {
    lower_bound: usize,
    dimensions: Vec<usize>,
    values: Vec<Value>,
}

struct ErrorFrame {
    line: u32,
    retry: usize,
    next: usize,
    message: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum KeyMode {
    #[default]
    Off,
    On,
    Stop,
}

#[derive(Clone, Copy, Default)]
struct KeyTrap {
    target: Option<usize>,
    mode: KeyMode,
    pending: bool,
    active: bool,
}

struct ReturnFrame {
    ip: usize,
    key: Option<usize>,
}

struct FnFrame {
    slot: usize,
    return_ip: usize,
    call_site: usize,
    stack_base: usize,
    args: Vec<Value>,
    local_types: Vec<BasicType>,
    result_type: BasicType,
    modern: bool,
    returns_value: bool,
}

pub struct Vm {
    chunk: Chunk,
    ip: usize,
    stack: Vec<Value>,
    globals: Vec<Value>,
    print_col: usize,
    trace_enabled: bool,
    raw_mode: bool,
    data_ptr: usize,
    arrays: Vec<Option<BasicArray>>,
    error_handler: Option<usize>,
    error_frame: Option<ErrorFrame>,
    return_stack: Vec<ReturnFrame>,
    key_traps: [KeyTrap; 20],
    key_queue: VecDeque<KeyEvent>,
    rng_state: u32,
    screen_row: usize,
    last_error_code: u32,
    last_error_line: u32,
    fn_stack: Vec<FnFrame>,
    fn_defined: Vec<Option<usize>>,
    graphics: Option<Graphics>,
    text_width: usize,
    key_labels: bool,
    custom_keys: [Option<u8>; 6],
    files: FileTable,
    memory: Vec<u8>,
    memory_segment: u16,
    clock_offset: f64,
    music: PlayState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmStatus {
    Running,
    Stopped,
    Halted,
    SystemExit,
}

impl Drop for Vm {
    fn drop(&mut self) {
        let _ = self.leave_raw_mode();
    }
}

impl BasicArray {
    fn offset(&self, indices: &[usize]) -> Result<usize, String> {
        if indices.len() != self.dimensions.len() {
            return Err("wrong number of subscripts".into());
        }

        let mut offset = 0;

        for (&index, &size) in indices.iter().zip(self.dimensions.iter()) {
            let index = index.checked_sub(self.lower_bound).ok_or("subscript out of range")?;

            if index >= size {
                return Err("subscript out of range".into());
            }

            offset = offset * size + index;
        }

        Ok(offset)
    }
}

impl Vm {
    pub fn new(chunk: &Chunk) -> Self {
        Self {
            chunk: chunk.clone(),
            ip: 0,
            stack: Vec::new(),
            globals: chunk.globals
                .iter()
                .enumerate()
                .map(|(index, name)| {
                    let kind = chunk
                        .global_type(index)
                        .unwrap_or_else(|| { BasicType::stored(name) });

                    kind.default_value()
                })
                .collect(),
            print_col: 0,
            trace_enabled: false,
            raw_mode: false,
            data_ptr: 0,
            arrays: (0..chunk.arrays.len()).map(|_| None).collect(),
            error_handler: None,
            error_frame: None,
            return_stack: Vec::new(),
            key_traps: [KeyTrap::default(); 20],
            key_queue: VecDeque::new(),
            rng_state: 0x50000,
            screen_row: 1,
            last_error_code: 0,
            last_error_line: 0,
            fn_stack: Vec::new(),
            fn_defined: {
                let mut definitions = vec![None; chunk.function_names.len()];
                for (index, function) in chunk.functions.iter().enumerate() {
                    if function.modern {
                        definitions[function.slot] = Some(index);
                    }
                }
                definitions
            },
            graphics: None,
            text_width: 80,
            key_labels: false,
            custom_keys: [None; 6],
            files: FileTable::default(),
            memory: vec![0; MEMORY_SIZE],
            memory_segment: DEFAULT_SEGMENT,
            clock_offset: 0.0,
            music: PlayState::default(),
        }
    }

    fn pop(&mut self) -> Result<Value, String> {
        self.stack.pop().ok_or_else(|| "stack underflow".into())
    }

    fn pop_number(&mut self) -> Result<f64, String> {
        match self.pop()? {
            Value::Number(n) => Ok(n),
            _ => Err("expected number".into()),
        }
    }

    fn arg(&mut self) -> Result<usize, String> {
        let result = self.chunk.read_arg(self.ip)? as usize;
        self.ip += 4;
        Ok(result)
    }

    fn jump(&mut self, target: usize) -> Result<(), String> {
        if target >= self.chunk.code.len() {
            return Err("jump out of bounds".into());
        }
        self.ip = target;
        Ok(())
    }

    pub fn run(&mut self, out: &mut impl Write) -> Result<(), String> {
        let stdin = io::stdin();

        self.run_with_input(&mut stdin.lock(), out)
    }

    pub fn run_with_input(
        &mut self,
        input: &mut impl BufRead,
        out: &mut impl Write
    ) -> Result<(), String> {
        self.run_until_stop(input, out)?;
        Ok(())
    }

    pub fn run_until_stop(
        &mut self,
        input: &mut impl BufRead,
        out: &mut impl Write
    ) -> Result<VmStatus, String> {
        let result = self.run_loop(input, out);

        // 종료, 중단, 오류 발생 시 복구
        let cleanup = self.leave_raw_mode();

        match result {
            Ok(status) => {
                cleanup?;
                Ok(status)
            }

            Err(error) => Err(error),
        }
    }

    pub fn run_loop(
        &mut self,
        input: &mut impl BufRead,
        out: &mut impl Write
    ) -> Result<VmStatus, String> {
        loop {
            if let Some(graphics) = self.graphics.as_mut() {
                graphics.tick()?;
            }

            if self.stack.is_empty() && self.fn_stack.is_empty() {
                let is_statement_start = self.chunk.statements
                    .binary_search_by_key(&self.ip, |statement| statement.start)
                    .is_ok();

                if is_statement_start {
                    self.poll_key_traps()?;
                }
            }

            let offset = self.ip;

            if self.trace_enabled {
                if let Some(&line) = self.chunk.lines.get(offset) {
                    let is_line_start =
                        offset == 0 || self.chunk.lines.get(offset - 1).copied() != Some(line);

                    let is_implicit_halt =
                        offset + 1 == self.chunk.code.len() &&
                        self.chunk.code.get(offset) == Some(&(Op::Halt as u8));

                    if is_line_start && !is_implicit_halt {
                        self.write_text(out, &format!("[{line}]"))?;

                        out.flush().map_err(|e| e.to_string())?;
                    }
                }
            }

            let stack_depth = self.stack.len();

            // step은 반복당 반드시 한 번만 호출
            let status = match self.step(input, out) {
                Ok(status) => status,

                Err(e) => {
                    let offset = self.fn_stack
                        .first()
                        .filter(|frame| !frame.modern)
                        .map(|frame| frame.call_site)
                        .unwrap_or(offset);

                    self.fn_stack.clear();

                    let opcode = self.chunk.code
                        .get(offset)
                        .and_then(|&byte| Op::decode(byte).ok());

                    if e != "Interrupted" {
                        self.last_error_code = crate::builtins::error_code(&e);

                        self.last_error_line = self.chunk.lines.get(offset).copied().unwrap_or(0);
                    }

                    if let Some(handler) = self.error_handler {
                        // 오류 처리 루틴에서 발생한 오류는
                        // 다시 처리하지 않음
                        if
                            self.error_frame.is_none() &&
                            e != "Interrupted" &&
                            opcode.is_some() &&
                            offset < self.chunk.lines.len()
                        {
                            let frame = self.make_error_frame(offset, e.clone());

                            self.stack.clear();

                            self.error_frame = Some(frame);

                            self.jump(handler)?;

                            continue;
                        }
                    }

                    let line = self.chunk.lines.get(offset).copied().unwrap_or(0);

                    return Err(
                        format!(
                            "line {line} (byte {offset}, \
                        opcode {opcode:?}, \
                        stack depth {stack_depth}): {e}"
                        )
                    );
                }
            };

            match status {
                VmStatus::Running => {}

                VmStatus::Stopped => {
                    self.leave_raw_mode()?;

                    let line = self.chunk.lines.get(offset).copied().unwrap_or(0);

                    writeln!(out, "Break in {line}").map_err(|e| e.to_string())?;

                    self.print_col = 0;

                    self.screen_row = (self.screen_row + 1).min(25);

                    return Ok(VmStatus::Stopped);
                }

                VmStatus::Halted => {
                    self.files.close_all()?;

                    if self.graphics.is_some() {
                        self.leave_raw_mode()?;
                        out.flush().map_err(|e| e.to_string())?;

                        if let Some(graphics) = self.graphics.as_mut() {
                            graphics.wait_until_closed()?;
                        }

                        self.graphics = None;
                    }

                    return Ok(VmStatus::Halted);
                }

                VmStatus::SystemExit => {
                    self.files.close_all()?;
                    self.leave_raw_mode()?;
                    self.graphics = None;

                    out.flush().map_err(|e| e.to_string())?;

                    return Ok(VmStatus::SystemExit);
                }
            }
        }
    }

    fn step(&mut self, input: &mut impl BufRead, out: &mut impl Write) -> Result<VmStatus, String> {
        use Op::*;
        let byte = *self.chunk.code.get(self.ip).ok_or("instruction pointer out of bounds")?;
        self.ip += 1;
        match Op::decode(byte)? {
            Constant => {
                let index = self.arg()?;

                let value = *self.chunk.constants.get(index).ok_or("invalid constant index")?;

                self.stack.push(Value::Number(value));
            }

            StringConstant => {
                let index = self.arg()?;

                let value = self.chunk.strings.get(index).ok_or("invalid string index")?.clone();

                self.stack.push(Value::Text(value));
            }

            GetGlobal => {
                let index = self.arg()?;

                let value = self.globals.get(index).ok_or("invalid global index")?.clone();

                self.stack.push(value);
            }

            SetGlobal => {
                let index = self.arg()?;
                let value = self.pop()?;

                let kind = self.chunk.global_type(index).ok_or("Invalid global index")?;
                let value = kind.coerce(value)?;

                *self.globals.get_mut(index).ok_or("Invalid global index")? = value;
            }
            Neg => {
                let value = self.pop_number()?;
                self.stack.push(Value::Number(-value));
            }
            Print => {
                let value = self.pop()?.to_string();

                self.write_text(out, &value)?;
                self.write_text(out, "\n")?;
            }

            PrintComma => {
                let value = self.pop()?.to_string();

                self.write_text(out, &value)?;
                self.write_text(out, "\t")?;
            }

            PrintSemi => {
                let value = self.pop()?.to_string();

                self.write_text(out, &value)?;
            }
            PrintTab => {
                let n = self.pop_number()?;

                if !n.is_finite() || n.fract() != 0.0 || !(1.0..=255.0).contains(&n) {
                    return Err("invalid TAB position".into());
                }

                let target = if self.graphics.is_some() {
                    ((n as usize) - 1) % self.text_width
                } else {
                    (n as usize) - 1
                };

                // 목표 위치를 이미 지나쳤으면 다음 줄 이동
                if self.print_col > target {
                    self.write_text(out, "\n")?;
                }

                let spaces = target - self.print_col;

                self.write_text(out, &" ".repeat(spaces))?;
            }
            PrintSpc => {
                let n = self.pop_number()?;

                if !n.is_finite() || n.fract() != 0.0 || !(0.0..=255.0).contains(&n) {
                    return Err("invalid SPC count".into());
                }

                self.write_text(out, &" ".repeat(n as usize))?;
            }
            PrintNewline => {
                self.write_text(out, "\n")?;
            }
            PrintUsing => {
                let operand = self.arg()?;

                let newline = (operand & 1) != 0;
                let argc = operand >> 1;

                let start = self.stack.len().checked_sub(argc).ok_or("stack underflow")?;
                let values = self.stack.split_off(start);
                let pattern = match self.pop()? {
                    Value::Text(s) => s,
                    _ => {
                        return Err("type mismatch".into());
                    }
                };

                let text = crate::string_functions::format_using(&pattern, &values)?;

                self.write_text(out, &text)?;

                if newline {
                    self.write_text(out, "\n")?;
                }
            }
            PrintZone => {
                self.write_text(out, "\t")?;
            }
            List => {
                let end = self.pop_number()? as u32;
                let start = self.pop_number()? as u32;

                for (line, source) in &self.chunk.source_lines {
                    if *line >= start && *line <= end {
                        writeln!(out, "{} {}", line, source).map_err(|e| e.to_string())?;

                        self.print_col = 0;

                        self.screen_row = (self.screen_row + 1).min(25);
                    }
                }
            }
            Jump => {
                let target = self.arg()?;
                self.jump(target)?;
            }
            JumpIfFalse => {
                let target = self.arg()?;
                let condition = match self.pop()? {
                    Value::Boolean(v) => v,
                    Value::Number(n) => n != 0.0,

                    _ => {
                        return Err("Expected Boolean or numeric condition".into());
                    }
                };

                if !condition {
                    self.jump(target)?;
                }
            }
            ForCheck => {
                let step = self.pop_number()?;
                let limit = self.pop_number()?;
                let current = self.pop_number()?;

                let condition = if step > 0.0 {
                    current <= limit
                } else if step < 0.0 {
                    current >= limit
                } else {
                    return Err("FOR STEP must not be zero".into());
                };

                self.stack.push(Value::Number(bool_num(condition)));
            }
            ReadData => {
                let value = self.chunk.data.get(self.data_ptr).ok_or("Out of DATA")?.clone();

                self.data_ptr += 1;

                self.stack.push(value);
            }
            op @ (Input | InputString | InputRaw | InputStringRaw) => {
                self.leave_raw_mode()?;

                // 기본 물음표 출력 여부
                if matches!(op, Input | InputString) {
                    self.write_text(out, "? ")?;
                }

                out.flush().map_err(|e| e.to_string())?;

                let buffer = if self.graphics.is_some() {
                    self.read_graphics_line(out)?
                } else {
                    let mut buffer = String::new();
                    let count = input.read_line(&mut buffer).map_err(|e| e.to_string())?;
                    if count == 0 {
                        return Err("unexpected end of input".into());
                    }
                    buffer
                };

                // 문자열 또는 숫자 입력
                let value = if matches!(op, InputString | InputStringRaw) {
                    Value::Text(buffer.trim_end_matches(&['\r', '\n'][..]).to_string())
                } else {
                    let number = buffer
                        .trim()
                        .parse::<f64>()
                        .map_err(|_| "expected numeric input")?;

                    if !number.is_finite() {
                        return Err("input must be a finite number".into());
                    }

                    Value::Number(number)
                };

                self.stack.push(value);

                if self.graphics.is_none() {
                    self.print_col = 0;
                    self.screen_row = (self.screen_row + 1).min(25);
                }
            }
            PrintString => {
                let index = self.arg()?;

                let value = self.chunk.strings.get(index).ok_or("invalid string index")?.clone();

                self.write_text(out, &value)?;
                self.write_text(out, "\n")?;
            }
            Locate => {
                let mask = self.arg()?;

                // 스택이므로 역순으로 pop
                let cursor = if (mask & 0b100) != 0 {
                    let value = self.pop_number()?;

                    if !value.is_finite() {
                        return Err("invalid cursor value".into());
                    }

                    Some(value != 0.0)
                } else {
                    None
                };

                let col = if (mask & 0b010) != 0 {
                    Some(self.pop_screen_position(self.text_width as u32)?)
                } else {
                    None
                };

                let row = if (mask & 0b001) != 0 {
                    Some(self.pop_screen_position(25)?)
                } else {
                    None
                };

                if self.graphics.is_some() {
                    if let Some(c) = col {
                        self.print_col = (c as usize) - 1;
                    }
                    if let Some(r) = row {
                        self.screen_row = r as usize;
                    }
                    return Ok(VmStatus::Running);
                }

                // 커서 위치 이동
                match (row, col) {
                    (Some(r), Some(c)) => {
                        write!(out, "\x1b[{r};{c}H").map_err(|e| e.to_string())?;
                    }

                    (Some(r), None) => {
                        write!(out, "\x1b[{r}d").map_err(|e| e.to_string())?;
                    }

                    (None, Some(c)) => {
                        write!(out, "\x1b[{c}G").map_err(|e| e.to_string())?;
                    }

                    (None, None) => {}
                }

                // 커서 열 위치 동기화
                if let Some(c) = col {
                    self.print_col = (c as usize) - 1;
                }

                // 커서 행 위치 동기화
                if let Some(r) = row {
                    self.screen_row = r as usize;
                }

                // 커서 표시 여부
                if let Some(visible) = cursor {
                    if visible {
                        write!(out, "\x1b[?25h").map_err(|e| e.to_string())?;
                    } else {
                        write!(out, "\x1b[?25l").map_err(|e| e.to_string())?;
                    }
                }

                out.flush().map_err(|e| e.to_string())?;
            }
            Cls => {
                if let Some(graphics) = self.graphics.as_mut() {
                    graphics.cls();
                } else {
                    write!(out, "\x1b[2J\x1b[H").map_err(|e| e.to_string())?;

                    out.flush().map_err(|e| e.to_string())?;
                }

                self.print_col = 0;
                self.screen_row = 1;
            }
            Color => {
                const FG: [u8; 16] = [
                    30, 34, 32, 36, 31, 35, 33, 37, 90, 94, 92, 96, 91, 95, 93, 97,
                ];

                const BG: [u8; 8] = [40, 44, 42, 46, 41, 45, 43, 47];

                let mask = self.arg()?;

                if self.graphics.as_ref().is_some_and(|g| g.mode == 1) {
                    // SCREEN 1의 두 번째 인자는 팔레트 번호
                    let palette = if (mask & 2) != 0 {
                        Some(self.pop_color(255)? as u8)
                    } else {
                        None
                    };

                    // 첫 번째 인자는 배경색
                    let background = if (mask & 1) != 0 {
                        Some(self.pop_color(15)? as u8)
                    } else {
                        None
                    };

                    let graphics = self.graphics.as_mut().ok_or("graphics unavailable")?;

                    if mask == 0 {
                        graphics.set_cga_color(Some(0), Some(1));
                    } else {
                        graphics.set_cga_color(background, palette);
                    }

                    return Ok(VmStatus::Running);
                }

                if self.graphics.is_some() {
                    let bg = if (mask & 0b10) != 0 {
                        Some(self.pop_color(15)? as u8)
                    } else {
                        None
                    };

                    let fg = if (mask & 0b01) != 0 {
                        Some(self.pop_color(15)? as u8)
                    } else {
                        None
                    };

                    let graphics = self.graphics.as_mut().ok_or("graphics unavailable")?;

                    if mask == 0 {
                        graphics.foreground = 15;
                        graphics.background = 0;
                    }

                    if let Some(color) = fg {
                        graphics.foreground = color;
                    }

                    if let Some(color) = bg {
                        graphics.background = color;
                    }

                    return Ok(VmStatus::Running);
                }

                // 스택이므로 배경색부터 pop
                let bg = if (mask & 0b10) != 0 { Some(self.pop_color(7)?) } else { None };

                let fg = if (mask & 0b01) != 0 { Some(self.pop_color(31)?) } else { None };

                // 인자가 없으면 기본 색상 복구
                if mask == 0 {
                    write!(out, "\x1b[0m").map_err(|e| e.to_string())?;
                }

                if let Some(color) = fg {
                    let blink = if color >= 16 { 5 } else { 25 };

                    write!(out, "\x1b[{};{}m", blink, FG[color % 16]).map_err(|e| e.to_string())?;
                }

                if let Some(color) = bg {
                    write!(out, "\x1b[{}m", BG[color]).map_err(|e| e.to_string())?;
                }

                out.flush().map_err(|e| e.to_string())?;
            }
            Tron => {
                self.trace_enabled = true;
            }
            Troff => {
                self.trace_enabled = false;
            }
            InkeyString => {
                out.flush().map_err(|e| e.to_string())?;

                let key = self.read_inkey()?;

                self.stack.push(Value::Text(key));
            }
            InputDollar => {
                let count = self.pop_number()?;

                if !count.is_finite() || count.fract() != 0.0 || !(0.0..=255.0).contains(&count) {
                    return Err("illegal INPUT$ length".into());
                }

                out.flush().map_err(|e| e.to_string())?;

                let value = self.read_input_chars(count as usize)?;

                self.stack.push(Value::Text(value));
            }
            DimArray => {
                let slot = self.arg()?;

                let bounds = self.pop_array_indices()?;

                let base = self.chunk.array_base;

                let mut dimensions = Vec::new();

                for bound in bounds {
                    if bound < base {
                        return Err("subscript out of range".into());
                    }

                    dimensions.push(bound - base + 1);
                }

                let mut total = 1usize;

                for &size in &dimensions {
                    total = total.checked_mul(size).ok_or("array too large")?;

                    if total > 1_000_000 {
                        return Err("array too large".into());
                    }
                }

                let name = self.chunk.arrays.get(slot).ok_or("invalid array slot")?;
                let kind = BasicType::stored(name);
                let default = kind.default_value();
                let array = self.arrays.get_mut(slot).ok_or("invalid array slot")?;

                if array.is_some() {
                    return Err("duplicate DIM".into());
                }

                *array = Some(BasicArray {
                    lower_bound: base,

                    dimensions,
                    values: vec![default; total],
                });
            }
            GetArray => {
                let slot = self.arg()?;
                let indices = self.pop_array_indices()?;

                let array = self.arrays
                    .get(slot)
                    .and_then(Option::as_ref)
                    .ok_or("array not dimensioned")?;

                let offset = array.offset(&indices)?;
                let value = array.values[offset].clone();

                self.stack.push(value);
            }
            SetArray => {
                let slot = self.arg()?;
                let value = self.pop()?;
                let indices = self.pop_array_indices()?;
                let name = self.chunk.arrays.get(slot).ok_or("invalid array slot")?;
                let kind = BasicType::stored(name);
                let value = kind.coerce(value)?;
                let array = self.arrays
                    .get_mut(slot)
                    .and_then(Option::as_mut)
                    .ok_or("array not dimensioned")?;
                let offset = array.offset(&indices)?;

                array.values[offset] = value;
            }
            op @ (OnGoto | OnGosub) => {
                let table = self.arg()?;
                let value = self.pop_number()?.round();

                if !value.is_finite() || !(0.0..=255.0).contains(&value) {
                    return Err("Illegal function call".into());
                }

                let index = value as usize;
                let (_, targets) = self.chunk.on_tables.get(table).ok_or("invalid ON jump table")?;

                if index > 0 {
                    if let Some(&line) = targets.get(index - 1) {
                        // 실행 시점에 선택된 행번호의 주소 검색
                        let target = self.chunk.line_addresses
                            .get(&line)
                            .copied()
                            .ok_or_else(|| { format!("undefined target {line}") })?;

                        if op == OnGosub {
                            self.gosub(target as usize)?;
                        } else {
                            self.jump(target as usize)?;
                        }
                    }
                }
            }
            SetErrorHandler => {
                let target = self.arg()?;

                self.error_handler = Some(target);
            }
            ClearErrorHandler => {
                self.error_handler = None;

                // 오류 처리 루틴 내부에서 비활성화하면
                // 원래 오류를 다시 발생시킴
                if let Some(frame) = self.error_frame.take() {
                    return Err(format!("line {}: {}", frame.line, frame.message));
                }
            }
            Resume => {
                self.resume_error(None, false)?;
            }
            ResumeNext => {
                self.resume_error(None, true)?;
            }
            ResumeAt => {
                let target = self.arg()?;
                self.resume_error(Some(target), false)?;
            }
            Gosub => {
                let target = self.arg()?;
                self.gosub(target)?;
            }

            Return => {
                let frame = self.return_stack.pop().ok_or("RETURN without GOSUB")?;

                self.jump(frame.ip)?;

                if let Some(index) = frame.key {
                    let trap = &mut self.key_traps[index];

                    trap.active = false;

                    if trap.mode != KeyMode::Off {
                        trap.mode = KeyMode::On;
                    }
                }
            }
            OnKeyGosub => {
                let target = self.arg()?;
                let index = self.pop_key_index()?;

                self.key_traps[index].target = Some(target);
                self.key_traps[index].pending = false;
            }

            ClearKeyHandler => {
                let index = self.pop_key_index()?;

                self.key_traps[index].target = None;
                self.key_traps[index].pending = false;
            }

            KeyOn => {
                let index = self.pop_key_index()?;

                self.key_traps[index].mode = KeyMode::On;
            }

            KeyOff => {
                let index = self.pop_key_index()?;

                self.key_traps[index].mode = KeyMode::Off;
                self.key_traps[index].pending = false;
            }

            KeyStop => {
                let index = self.pop_key_index()?;

                self.key_traps[index].mode = KeyMode::Stop;
            }
            CallString => {
                let operand = self.arg()?;

                let id = operand >> 8;
                let argc = operand & 0xff;

                let start = self.stack.len().checked_sub(argc).ok_or("Stack underflow")?;
                let args = self.stack.split_off(start);
                let result = if
                    crate::string_functions::FUNCTIONS.get(id).is_some_and(|f| f.0 == "TIME$")
                {
                    if !args.is_empty() {
                        return Err("Wrong number of arguments".into());
                    }
                    Value::Text(self.time_string())
                } else {
                    crate::string_functions::call(id, &args)?
                };

                self.stack.push(result);
            }
            CallBuiltin => {
                let operand = self.arg()?;

                let id = operand >> 8;
                let argc = operand & 0xff;

                self.call_builtin(id, argc)?;
            }

            Randomize => {
                let mode = self.arg()?;

                let seed = if mode == 0 {
                    use std::time::{ SystemTime, UNIX_EPOCH };

                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_err(|e| e.to_string())?
                        .as_nanos() as u64
                } else {
                    let n = self.pop_number()?;

                    if !n.is_finite() {
                        return Err("Illegal function call".into());
                    }

                    n.to_bits()
                };

                self.rng_state = ((seed ^ (seed >> 32)) as u32) & 0x00ff_ffff;
            }

            RaiseError => {
                let n = self.pop_number()?.round();

                if !n.is_finite() || !(1.0..=254.0).contains(&n) {
                    return Err("Illegal function call".into());
                }

                let code = n as u32;

                return Err(format!("BASIC error {code}"));
            }
            RestoreData => {
                let index = self.arg()?;

                if index > self.chunk.data.len() {
                    return Err("invalid DATA position".into());
                }

                self.data_ptr = index;
            }
            DefineFn => {
                let definition = self.arg()?;

                let function = self.chunk.functions
                    .get(definition)
                    .ok_or("invalid function definition")?;

                let active = self.fn_defined.get_mut(function.slot).ok_or("invalid function slot")?;

                *active = Some(definition);
            }
            CallUser => {
                let call_site = self.ip - 1;

                let operand = self.arg()?;

                let slot = operand >> 8;
                let argc = operand & 0xff;

                self.call_user_function(slot, argc, call_site)?;
            }
            GetLocal => {
                let slot = self.arg()?;
                let value = self.fn_stack
                    .last()
                    .and_then(|frame| frame.args.get(slot))
                    .ok_or("invalid local slot")?
                    .clone();

                self.stack.push(value);
            }
            SetLocal => {
                let slot = self.arg()?;
                let value = self.pop()?;
                let frame = self.fn_stack.last_mut().ok_or("missing function frame")?;
                let kind = *frame.local_types.get(slot).ok_or("invalid local slot")?;

                *frame.args.get_mut(slot).ok_or("invalid local slot")? = kind.coerce(value)?;
            }
            ReturnFn => {
                self.return_user_function()?;
            }
            Screen => {
                let mask = self.arg()?;

                self.screen_mode(mask)?;
            }

            op @ (Pset | Preset) => {
                let has_color = self.arg()? != 0;
                let color = if has_color { Some(self.pop_graphics_color()? as u8) } else { None };
                let y = self.pop_graphics_int()?;
                let x = self.pop_graphics_int()?;
                let graphics = self.graphics
                    .as_mut()
                    .ok_or("illegal function call: graphics required")?;
                let color = color.unwrap_or(
                    if op == Pset {
                        graphics.foreground
                    } else {
                        graphics.background
                    }
                );

                graphics.pset(x, y, color);
                graphics.last_point = (x, y);
            }
            Point => {
                let y = self.pop_graphics_int()?;
                let x = self.pop_graphics_int()?;
                let graphics = self.graphics
                    .as_ref()
                    .ok_or("illegal function call: graphics required")?;
                let color = graphics.point(x, y);

                self.stack.push(Value::Number(color as f64));
            }
            Line => {
                let flags = self.arg()?;

                // 스타일
                let mut style = if (flags & 16) != 0 {
                    self.pop_graphics_int()? as u16
                } else {
                    0xffff
                };

                // 색상
                let color = if (flags & 1) != 0 {
                    Some(self.pop_graphics_color()? as u8)
                } else {
                    None
                };

                let y2 = self.pop_graphics_int()?;
                let x2 = self.pop_graphics_int()?;

                let start = if (flags & 8) != 0 {
                    None
                } else {
                    let y1 = self.pop_graphics_int()?;
                    let x1 = self.pop_graphics_int()?;

                    Some((x1, y1))
                };

                let graphics = self.graphics
                    .as_mut()
                    .ok_or("illegal function call: graphics required")?;

                let (x1, y1) = start.unwrap_or(graphics.last_point);

                let color = color.unwrap_or(graphics.foreground);

                if (flags & 4) != 0 {
                    // BF
                    graphics.rectangle(x1, y1, x2, y2, color, true, style);
                } else if (flags & 2) != 0 {
                    // B
                    graphics.rectangle(x1, y1, x2, y2, color, false, style);
                } else {
                    // 일반 직선
                    graphics.line(x1, y1, x2, y2, color, &mut style);
                }
            }
            Circle => {
                let mask = self.arg()?;
                let aspect = if (mask & 8) != 0 { self.pop_number()? } else { 1.0 };
                let end = if (mask & 4) != 0 { self.pop_number()? } else { std::f64::consts::TAU };
                let start = if (mask & 2) != 0 { self.pop_number()? } else { 0.0 };
                let color = if (mask & 1) != 0 {
                    Some(self.pop_graphics_color()? as u8)
                } else {
                    None
                };
                let radius = self.pop_number()?;

                let y = self.pop_graphics_int()?;
                let x = self.pop_graphics_int()?;

                let graphics = self.graphics.as_mut().ok_or("graphics required")?;
                let color = color.unwrap_or(graphics.foreground);

                graphics.ellipse(x, y, radius, color, start, end, aspect)?;
            }
            Paint => {
                let mask = self.arg()?;
                let border = if (mask & 2) != 0 {
                    Some(self.pop_graphics_color()? as u8)
                } else {
                    None
                };
                let color = if (mask & 1) != 0 {
                    Some(self.pop_graphics_color()? as u8)
                } else {
                    None
                };

                let y = self.pop_graphics_int()?;
                let x = self.pop_graphics_int()?;

                let graphics = self.graphics
                    .as_mut()
                    .ok_or("illegal function call: graphics required")?;

                let color = color.unwrap_or(graphics.foreground);

                let border = border.unwrap_or(color);

                graphics.paint(x, y, color, border);
            }
            Pcopy => {
                let destination = self.pop_graphics_int()?;
                let source = self.pop_graphics_int()?;

                if source < 0 || destination < 0 {
                    return Err("illegal screen page".into());
                }

                let graphics = self.graphics
                    .as_mut()
                    .ok_or("illegal function call: graphics required")?;

                graphics.pcopy(source as usize, destination as usize)?;
            }
            ScreenChar => {
                let col = self.pop_screen_position(TEXT_COLS as u32)? as usize;
                let row = self.pop_screen_position(TEXT_ROWS as u32)? as usize;
                let graphics = self.graphics.as_ref().ok_or("graphics required")?;
                let code = graphics.screen_char(row, col)?;

                self.stack.push(Value::Number(code as f64));
            }
            Draw => {
                let source = match self.pop()? {
                    Value::Text(text) => text,
                    _ => {
                        return Err("Type mismatch".into());
                    }
                };
                let graphics = self.graphics.as_mut().ok_or("graphics required")?;

                graphics.draw_macro(&source)?;
            }
            KeyDefine => {
                let text = match self.pop()? {
                    Value::Text(text) => text,
                    _ => {
                        return Err("Type mismatch".into());
                    }
                };

                let index = self.pop_key_index()?;

                if index < 14 {
                    return Err("KEY 1-10 macro definitions not implemented".into());
                }

                let bytes: Vec<u32> = text
                    .chars()
                    .map(|ch| ch as u32)
                    .collect();

                if bytes.len() != 2 || bytes[0] != 0 || bytes[1] > 255 {
                    return Err("Illegal function call: invalid KEY definition".into());
                }

                self.custom_keys[index - 14] = Some(bytes[1] as u8);
                self.key_traps[index].pending = false;
            }
            KeyDisplay => {
                let enabled = self.arg()? != 0;
                self.key_labels = enabled;
                if let Some(graphics) = self.graphics.as_mut() {
                    graphics.key_labels = enabled;
                }
            }
            Width => {
                let width = self.pop_graphics_int()?;

                if width != 40 && width != 80 {
                    return Err("Illegal function call".into());
                }

                if self.graphics.is_some() && width != 40 {
                    return Err("SCREEN 7 requires WIDTH 40".into());
                }

                self.text_width = width as usize;
                self.print_col = 0;
                self.screen_row = 1;
            }

            Palette => {
                let mode = self.arg()?;

                if mode == 0 {
                    let graphics = self.graphics.as_mut().ok_or("graphics required")?;

                    graphics.reset_palette();
                } else {
                    let color = self.pop_color(63)?;
                    let attribute = self.pop_color(15)?;
                    let graphics = self.graphics.as_mut().ok_or("graphics required")?;
                    graphics.set_palette(attribute, color)?;
                }
            }
            GetSprite => {
                let operand = self.arg()?;

                let (slot, offset) = self.sprite_address(operand)?;

                // 스택에서 좌표를 역순으로 꺼냄
                let y2 = self.pop_graphics_int()?;
                let x2 = self.pop_graphics_int()?;

                let y1 = self.pop_graphics_int()?;
                let x1 = self.pop_graphics_int()?;

                let graphics = self.graphics
                    .as_mut()
                    .ok_or("illegal function call: graphics required")?;

                let words = graphics.get_sprite(x1, y1, x2, y2)?;

                let array = self.arrays
                    .get_mut(slot)
                    .and_then(Option::as_mut)
                    .ok_or("array not dimensioned")?;

                let end = offset.checked_add(words.len()).ok_or("sprite array too small")?;

                let destination = array.values
                    .get_mut(offset..end)
                    .ok_or("sprite array too small")?;

                // 기존 BASIC 배열에 저장
                for (value, word) in destination.iter_mut().zip(words) {
                    *value = Value::Number(word as f64);
                }
            }
            PutSprite => {
                let operand = self.arg()?;

                let mode = PutMode::decode(operand & 7)?;
                let (slot, offset) = self.sprite_address(operand)?;
                let y = self.pop_graphics_int()?;
                let x = self.pop_graphics_int()?;
                let words = self.read_sprite_words(slot, offset)?;
                let graphics = self.graphics
                    .as_mut()
                    .ok_or("illegal function call: graphics required")?;

                graphics.put_sprite(x, y, &words, mode)?;
            }
            MapCoord => {
                let flags = self.arg()?;

                let y = self.pop_number()?;
                let x = self.pop_number()?;

                let graphics = self.graphics.as_ref().ok_or("graphics required")?;
                let anchor = if (flags & 1) != 0 && (flags & 2) != 0 {
                    let base = self.stack.len().checked_sub(2).ok_or("stack underflow")?;

                    match (&self.stack[base], &self.stack[base + 1]) {
                        (Value::Number(px), Value::Number(py)) => { (*px as i32, *py as i32) }

                        _ => {
                            return Err("Type mismatch".into());
                        }
                    }
                } else {
                    graphics.last_point
                };

                let (px, py) = graphics.map_coord(x, y, (flags & 1) != 0, anchor)?;

                self.stack.push(Value::Number(px as f64));
                self.stack.push(Value::Number(py as f64));
            }
            SetView => {
                let flags = self.arg()?;

                if flags == 0 {
                    let graphics = self.graphics.as_mut().ok_or("graphics required")?;

                    graphics.reset_view();
                } else {
                    let border = if (flags & 8) != 0 {
                        Some(self.pop_graphics_color()? as u8)
                    } else {
                        None
                    };

                    let fill = if (flags & 4) != 0 {
                        Some(self.pop_graphics_color()? as u8)
                    } else {
                        None
                    };

                    let y2 = self.pop_graphics_int()?;
                    let x2 = self.pop_graphics_int()?;

                    let y1 = self.pop_graphics_int()?;
                    let x1 = self.pop_graphics_int()?;

                    let graphics = self.graphics.as_mut().ok_or("graphics required")?;

                    graphics.set_view(x1, y1, x2, y2, (flags & 2) != 0, fill, border)?;
                }
            }
            SetWindow => {
                let flags = self.arg()?;

                if flags == 0 {
                    let graphics = self.graphics.as_mut().ok_or("graphics required")?;

                    graphics.reset_window();
                } else {
                    let y2 = self.pop_number()?;
                    let x2 = self.pop_number()?;

                    let y1 = self.pop_number()?;
                    let x1 = self.pop_number()?;

                    let graphics = self.graphics.as_mut().ok_or("graphics required")?;

                    graphics.set_window(x1, y1, x2, y2, (flags & 2) != 0)?;
                }
            }
            PointCoord => {
                let mode = self.pop_graphics_int()?;

                let graphics = self.graphics.as_ref().ok_or("graphics required")?;

                let result = graphics.point_position(mode)?;

                self.stack.push(Value::Number(result));
            }
            OpenFile => {
                let mode = self.arg()?;
                let (path, number, mode) = if mode == 3 {
                    let path = self.pop_text()?;
                    let number = self.pop_file_number()?;
                    let mode = self.pop_text()?.to_ascii_uppercase();
                    let mode = match mode.as_str() {
                        "I" => 0,
                        "O" => 1,
                        "A" => 2,

                        _ => {
                            return Err("Bad file mode".into());
                        }
                    };
                    (path, number, mode)
                } else {
                    let number = self.pop_file_number()?;
                    let path = self.pop_text()?;
                    (path, number, mode)
                };
                self.files.open(&path, number, mode)?;
            }
            CloseFile => {
                let number = self.pop_file_number()?;
                self.files.close(number)?;
            }
            CloseAll => {
                self.files.close_all()?;
            }
            FileWrite => {
                let mode = self.arg()?;
                match mode {
                    0 | 2 => {
                        let value = self.pop()?;
                        let number = self.file_number_at(0)?;
                        let text = if mode == 2 {
                            match value {
                                Value::Text(text) => {
                                    format!("\"{}\"", text.replace('"', "\"\""))
                                }
                                Value::Number(n) => { n.to_string() }
                                Value::Boolean(v) => {
                                    if v { "True".into() } else { "False".into() }
                                }
                                Value::Record { .. } => {
                                    return Err(
                                        "WRITE requires a scalar value, not a record".into()
                                    );
                                }
                            }
                        } else {
                            value.to_string()
                        };
                        self.files.write_text(number, &text)?;
                    }
                    1 => {
                        let number = self.file_number_at(0)?;
                        self.files.print_zone(number)?;
                    }
                    3 => {
                        let number = self.file_number_at(0)?;
                        self.files.write_text(number, ",")?;
                    }
                    4 | 5 => {
                        let n = self.pop_number()?;

                        if !n.is_finite() || n.fract() != 0.0 || !(0.0..=255.0).contains(&n) {
                            return Err("Illegal function call".into());
                        }
                        let number = self.file_number_at(0)?;
                        if mode == 4 {
                            if n < 1.0 {
                                return Err("Illegal function call".into());
                            }
                            let target = (n as usize) - 1;
                            let current = self.files.column(number)?;
                            if current > target {
                                self.files.newline(number)?;
                            }
                            let current = self.files.column(number)?;
                            self.files.write_text(number, &" ".repeat(target - current))?;
                        } else {
                            self.files.write_text(number, &" ".repeat(n as usize))?;
                        }
                    }
                    _ => {
                        return Err("invalid file write mode".into());
                    }
                }
            }
            FileFinish => {
                let newline = self.arg()? != 0;
                let number = self.pop_file_number()?;
                if newline {
                    self.files.newline(number)?;
                }
            }
            FileRead => {
                let flags = self.arg()?;
                let is_string = (flags & 1) != 0;
                let is_array = (flags & 2) != 0;
                let whole_line = (flags & 4) != 0;
                let depth = if is_array {
                    // 배열 인덱스 위에 있는 차원 개수
                    let rank = match self.stack.last() {
                        Some(Value::Number(n)) if n.fract() == 0.0 && (1.0..=8.0).contains(n) => {
                            *n as usize
                        }
                        _ => {
                            return Err("invalid array rank".into());
                        }
                    };
                    rank + 1
                } else {
                    0
                };
                let number = self.file_number_at(depth)?;
                let text = if whole_line {
                    self.files.read_line(number)?
                } else {
                    self.files.read_field(number)?
                };
                let value = if is_string {
                    Value::Text(text)
                } else {
                    let normalized = text.trim().replace('D', "E").replace('d', "e");
                    let number = normalized.parse::<f64>().map_err(|_| "expected numeric input")?;
                    if !number.is_finite() {
                        return Err("Overflow".into());
                    }
                    Value::Number(number)
                };
                self.stack.push(value);
            }
            KillFile => {
                let path = self.pop_text()?;
                self.files.kill(&path)?;
            }
            RenameFile => {
                let destination = self.pop_text()?;
                let source = self.pop_text()?;
                self.files.rename(&source, &destination)?;
            }
            FilesList => {
                let path = self.pop_text()?;
                let names = self.files.list_files(&path)?;
                for name in names {
                    self.write_text(out, &name)?;
                    self.write_text(out, "\n")?;
                }
                out.flush().map_err(|e| e.to_string())?;
            }
            Poke => {
                let value = self.pop_number()?.round();

                if !value.is_finite() || !(0.0..=255.0).contains(&value) {
                    return Err("Illegal function call".into());
                }

                let offset = self.pop_memory_word()?;
                let address = self.memory_address(offset);

                self.memory[address] = value as u8;
            }
            DefSeg => {
                let mode = self.arg()?;

                if mode == 0 {
                    self.memory_segment = DEFAULT_SEGMENT;
                } else {
                    self.memory_segment = self.pop_memory_word()?;
                }
            }
            Beep => {
                self.beep(out)?;
            }
            Stop => {
                return Ok(VmStatus::Stopped);
            }
            Halt => {
                return Ok(VmStatus::Halted);
            }
            System => {
                return Ok(VmStatus::SystemExit);
            }
            SetTime => {
                let text = self.pop_text()?;
                self.set_time_string(&text)?;
            }
            PlayMusic => {
                let value = self.pop()?;
                let Value::Text(source) = value else {
                    return Err("type mismatch".into());
                };

                self.music.play(&source)?;
            }
            Sound => {
                let duration = self.pop_number()?;
                let frequency = self.pop_number()?;

                // 주파수 검사
                if !frequency.is_finite() || !(37.0..=32767.0).contains(&frequency) {
                    return Err("illegal function call".into());
                }

                // 재생 시간 검사
                if !duration.is_finite() || !(0.0..=65535.0).contains(&duration) {
                    return Err("illegal function call".into());
                }

                // GW-BASIC 클럭 틱 -> 밀리초
                let ms = ((duration * 1000.0) / 18.2).round() as u64;

                crate::music::play_tone(frequency.round() as u32, ms)?;
            }
            BoolConstant => {
                let value = match self.arg()? {
                    0 => false,
                    1 => true,
                    _ => {
                        return Err("Invalid Boolean literal".into());
                    }
                };

                self.stack.push(Value::Boolean(value));
            }
            ParseBoolean => {
                let text = self.pop_text()?;

                let value = match text.trim().to_ascii_uppercase().as_str() {
                    "TRUE" => true,
                    "FALSE" => false,

                    _ => {
                        return Err("Expected True or False".into());
                    }
                };

                self.stack.push(Value::Boolean(value));
            }
            NewRecord => {
                let type_id = u32::try_from(self.arg()?).map_err(|_| "Invalid record type")?;
                let value = self.chunk.default_value(BasicType::Record(type_id))?;

                self.stack.push(value);
            }

            GetField => {
                let index = self.arg()?;
                let value = self.pop()?;

                let Value::Record { fields, .. } = value else {
                    return Err("Field access requires a record".into());
                };

                let field = fields
                    .get(index)
                    .ok_or("Invalid or uninitialized record field")?
                    .clone();

                self.stack.push(field);
            }

            SetFieldPath => {
                let index = self.arg()?;
                let mut record = self.pop()?;
                let value = self.pop()?;
                let path = self.chunk.field_paths.get(index).ok_or("Invalid record field path")?;

                Self::set_record_field(&self.chunk, &mut record, path, value)?;

                self.stack.push(record);
            }
            op @ (And | Or | Xor | Eqv | Imp) => {
                let rhs = self.pop()?;
                let lhs = self.pop()?;

                let result = match (lhs, rhs) {
                    // Boolean 논리 연산
                    (Value::Boolean(a), Value::Boolean(b)) => {
                        Value::Boolean(match op {
                            And => a && b,
                            Or => a || b,
                            Xor => a ^ b,
                            Eqv => a == b,
                            Imp => !a || b,

                            _ => unreachable!(),
                        })
                    }

                    // 기존 BASIC 숫자 비트 연산
                    (Value::Number(a), Value::Number(b)) => {
                        let a = Self::number_to_integer(a)?;
                        let b = Self::number_to_integer(b)?;

                        let result = match op {
                            And => a & b,
                            Or => a | b,
                            Xor => a ^ b,
                            Eqv => !(a ^ b),
                            Imp => !a | b,

                            _ => unreachable!(),
                        };

                        Value::Number(result as f64)
                    }

                    _ => {
                        return Err("Type mismatch in logical operation".into());
                    }
                };

                self.stack.push(result);
            }
            Not => {
                let value = match self.pop()? {
                    Value::Boolean(v) => { Value::Boolean(!v) }
                    Value::Number(n) => { Value::Number(!Self::number_to_integer(n)? as f64) }
                    _ => {
                        return Err("NOT requires Boolean or numeric operand".into());
                    }
                };

                self.stack.push(value);
            }
            Pow => {
                let b = self.pop_number()?;
                let a = self.pop_number()?;

                if !a.is_finite() || !b.is_finite() {
                    return Err("Overflow".into());
                }

                // 0의 음수 제곱
                if a == 0.0 && b < 0.0 {
                    return Err("division by zero".into());
                }

                // 음수의 소수 제곱
                if a < 0.0 && b.fract() != 0.0 {
                    return Err("Illegal function call".into());
                }

                let result = a.powf(b);

                if result.is_nan() {
                    return Err("Illegal function call".into());
                }

                if !result.is_finite() {
                    return Err("Overflow".into());
                }

                self.stack.push(Value::Number(result));
            }
            op @ (Mod | IntDiv) => {
                let b = self.pop_integer()?;
                let a = self.pop_integer()?;

                if b == 0 {
                    return Err("division by zero".into());
                }

                let result = match op {
                    IntDiv => { a.checked_div(b).ok_or("Overflow")? }

                    Mod => {
                        // i16 최소값 연산 중 오버플로 방지
                        ((a as i32) % (b as i32)) as i16
                    }

                    _ => unreachable!(),
                };

                self.stack.push(Value::Number(result as f64));
            }
            op @ (Add | Sub | Mul | Div | Eq | Ne | Lt | Le | Gt | Ge) => {
                let rhs = self.pop()?;
                let lhs = self.pop()?;

                let result = match (lhs, rhs) {
                    (Value::Number(a), Value::Number(b)) => {
                        match op {
                            Add => Value::Number(a + b),
                            Sub => Value::Number(a - b),
                            Mul => Value::Number(a * b),

                            Div => {
                                if b == 0.0 {
                                    return Err("Division by zero".into());
                                }

                                Value::Number(a / b)
                            }

                            Eq => self.comparison(a == b),
                            Ne => self.comparison(a != b),
                            Lt => self.comparison(a < b),
                            Le => self.comparison(a <= b),
                            Gt => self.comparison(a > b),
                            Ge => self.comparison(a >= b),

                            _ => unreachable!(),
                        }
                    }

                    (Value::Text(mut a), Value::Text(b)) => {
                        match op {
                            Add => {
                                a.push_str(&b);
                                Value::Text(a)
                            }

                            Eq => self.comparison(a == b),
                            Ne => self.comparison(a != b),
                            Lt => self.comparison(a < b),
                            Le => self.comparison(a <= b),
                            Gt => self.comparison(a > b),
                            Ge => self.comparison(a >= b),

                            _ => {
                                return Err("Invalid string operation".into());
                            }
                        }
                    }

                    (Value::Boolean(a), Value::Boolean(b)) => {
                        match op {
                            Eq => Value::Boolean(a == b),
                            Ne => Value::Boolean(a != b),

                            _ => {
                                return Err("Invalid Boolean operation".into());
                            }
                        }
                    }

                    _ => {
                        return Err("Type mismatch".into());
                    }
                };

                self.stack.push(result);
            }
        }
        Ok(VmStatus::Running)
    }

    fn write_text(&mut self, out: &mut impl Write, text: &str) -> Result<(), String> {
        if self.graphics.is_some() {
            return self.write_graphics_text(text);
        }

        if self.raw_mode {
            write!(out, "{}", text.replace('\n', "\r\n")).map_err(|e| e.to_string())?;
        } else {
            write!(out, "{text}").map_err(|e| e.to_string())?;
        }

        for c in text.chars() {
            match c {
                '\n' => {
                    self.print_col = 0;

                    self.screen_row = (self.screen_row + 1).min(25);
                }

                '\r' => {
                    self.print_col = 0;
                }

                '\t' => {
                    self.print_col += 8 - (self.print_col % 8);
                }

                _ => {
                    self.print_col += 1;
                }
            }
        }

        Ok(())
    }

    fn pop_screen_position(&mut self, max: u32) -> Result<u32, String> {
        let value = self.pop_number()?;

        if !value.is_finite() || value.fract() != 0.0 || value < 1.0 || value > (max as f64) {
            return Err("illegal screen position".into());
        }

        Ok(value as u32)
    }

    fn pop_color(&mut self, max: usize) -> Result<usize, String> {
        let value = self.pop_number()?;

        if !value.is_finite() || value.fract() != 0.0 || value < 0.0 || value > (max as f64) {
            return Err("illegal color value".into());
        }

        Ok(value as usize)
    }

    pub fn set_trace(&mut self, enabled: bool) {
        self.trace_enabled = enabled;
    }

    pub fn trace_enabled(&self) -> bool {
        self.trace_enabled
    }

    fn enter_raw_mode(&mut self) -> Result<(), String> {
        if !self.raw_mode {
            enable_raw_mode().map_err(|e| e.to_string())?;

            self.raw_mode = true;
        }

        Ok(())
    }

    fn leave_raw_mode(&mut self) -> Result<(), String> {
        if self.raw_mode {
            disable_raw_mode().map_err(|e| e.to_string())?;

            self.raw_mode = false;
        }

        Ok(())
    }

    fn read_inkey(&mut self) -> Result<String, String> {
        while let Some(key) = self.next_input_key(false)? {
            let value = match key.code {
                KeyCode::Char(c) => c.to_string(),

                KeyCode::Enter => "\r".into(),
                KeyCode::Esc => "\x1b".into(),
                KeyCode::Backspace => "\x08".into(),
                KeyCode::Tab => "\t".into(),

                KeyCode::Up => "\0H".into(),
                KeyCode::Down => "\0P".into(),
                KeyCode::Left => "\0K".into(),
                KeyCode::Right => "\0M".into(),

                KeyCode::F(n) if (1..=10).contains(&n) => { format!("\0{}", char::from(58 + n)) }

                _ => {
                    continue;
                }
            };

            return Ok(value);
        }

        Ok(String::new())
    }

    fn read_input_chars(&mut self, count: usize) -> Result<String, String> {
        let mut result = String::new();

        while result.chars().count() < count {
            let Some(key) = self.next_input_key(true)? else {
                continue;
            };

            let ch = match key.code {
                KeyCode::Char(c) => c,
                KeyCode::Enter => '\r',
                KeyCode::Tab => '\t',
                KeyCode::Esc => '\x1b',
                KeyCode::Backspace => '\x08',

                _ => {
                    continue;
                }
            };

            result.push(ch);
        }

        Ok(result)
    }

    fn pop_array_indices(&mut self) -> Result<Vec<usize>, String> {
        let rank = self.pop_number()?;

        if !rank.is_finite() || rank.fract() != 0.0 || !(1.0..=8.0).contains(&rank) {
            return Err("invalid array rank".into());
        }

        let mut indices = Vec::new();

        for _ in 0..rank as usize {
            let n = self.pop_number()?;

            if !n.is_finite() || n.fract() != 0.0 || !(0.0..=1000000.0).contains(&n) {
                return Err("invalid array subscript".into());
            }

            indices.push(n as usize);
        }

        indices.reverse();

        Ok(indices)
    }

    fn make_error_frame(&self, offset: usize, message: String) -> ErrorFrame {
        let line = self.chunk.lines.get(offset).copied().unwrap_or(0);

        // 중첩 IF 등의 경우 가장 안쪽 문장 선택
        let statement = self.chunk.statements
            .iter()
            .filter(|s| { offset >= s.start && offset < s.end })
            .max_by_key(|s| s.start);

        let (retry, next) = match statement {
            Some(s) => { (s.start, s.end) }

            None => { (offset, self.chunk.code.len() - 1) }
        };

        let next = next.min(self.chunk.code.len() - 1);

        ErrorFrame {
            line,
            retry,
            next,
            message,
        }
    }

    fn resume_error(&mut self, explicit: Option<usize>, resume_next: bool) -> Result<(), String> {
        let frame = self.error_frame.take().ok_or("RESUME without error")?;

        let target = if let Some(address) = explicit {
            address
        } else if resume_next {
            frame.next
        } else {
            frame.retry
        };

        self.stack.clear();

        self.jump(target)
    }

    fn gosub(&mut self, target: usize) -> Result<(), String> {
        let return_ip = self.ip;

        self.jump(target)?;

        self.return_stack.push(ReturnFrame {
            ip: return_ip,
            key: None,
        });

        Ok(())
    }

    fn pop_key_index(&mut self) -> Result<usize, String> {
        let n = self.pop_number()?;

        if !n.is_finite() || n.fract() != 0.0 || !(1.0..=20.0).contains(&n) {
            return Err("Illegal key number".into());
        }

        Ok((n as usize) - 1)
    }

    fn key_index(&self, key: &KeyEvent) -> Option<usize> {
        match key.code {
            KeyCode::F(n) if (1..=10).contains(&n) => {
                return Some((n as usize) - 1);
            }
            KeyCode::Up => {
                return Some(10);
            }
            KeyCode::Left => {
                return Some(11);
            }
            KeyCode::Right => {
                return Some(12);
            }
            KeyCode::Down => {
                return Some(13);
            }
            _ => {}
        }

        // 현재 사용자 정의 키는 modifier 0만 지원
        if !key.modifiers.is_empty() {
            return None;
        }

        let scan = Self::scan_code(key.code)?;

        self.custom_keys
            .iter()
            .position(|entry| *entry == Some(scan))
            .map(|index| index + 14)
    }

    fn read_terminal_key(&mut self, blocking: bool) -> Result<Option<KeyEvent>, String> {
        if self.graphics.is_some() {
            loop {
                let graphics = self.graphics.as_mut().ok_or("graphics unavailable")?;
                graphics.tick()?;
                if let Some(key) = graphics.pop_key() {
                    if
                        key.modifiers.contains(KeyModifiers::CONTROL) &&
                        matches!(key.code, KeyCode::Char('c' | 'C'))
                    {
                        return Err("Interrupted".into());
                    }
                    return Ok(Some(key));
                }
                if !blocking {
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        self.enter_raw_mode()?;

        loop {
            if !blocking && !event::poll(Duration::ZERO).map_err(|e| e.to_string())? {
                return Ok(None);
            }

            if let Event::Key(key) = event::read().map_err(|e| e.to_string())? {
                if key.kind == KeyEventKind::Release {
                    continue;
                }

                if
                    key.modifiers.contains(KeyModifiers::CONTROL) &&
                    matches!(key.code, KeyCode::Char('c' | 'C'))
                {
                    return Err("Interrupted".into());
                }

                return Ok(Some(key));
            }
        }
    }

    fn record_key_trap(&mut self, key: &KeyEvent) -> bool {
        // 오류 처리 중에는 키 이벤트를 발생시키지 않음
        if self.error_frame.is_some() {
            return false;
        }

        let Some(index) = self.key_index(key) else {
            return false;
        };

        let trap = &mut self.key_traps[index];

        if trap.target.is_none() || trap.mode == KeyMode::Off {
            return false;
        }

        trap.pending = true;

        true
    }

    fn poll_key_traps(&mut self) -> Result<(), String> {
        if self.error_frame.is_some() {
            return Ok(());
        }

        let enabled = self.key_traps
            .iter()
            .any(|trap| { trap.target.is_some() && trap.mode != KeyMode::Off });

        if !enabled || (self.graphics.is_none() && !io::stdin().is_terminal()) {
            return Ok(());
        }

        // 키보드 이벤트 확인
        for _ in 0..32 {
            let Some(key) = self.read_terminal_key(false)? else {
                break;
            };

            if !self.record_key_trap(&key) {
                self.key_queue.push_back(key);
            }
        }

        // 실행 가능한 이벤트 찾기
        for index in 0..self.key_traps.len() {
            let trap = self.key_traps[index];

            if trap.mode != KeyMode::On || !trap.pending || trap.active {
                continue;
            }

            if let Some(target) = trap.target {
                let return_ip = self.ip;

                self.jump(target)?;

                self.return_stack.push(ReturnFrame {
                    ip: return_ip,
                    key: Some(index),
                });

                self.key_traps[index].pending = false;
                self.key_traps[index].active = true;

                break;
            }
        }

        Ok(())
    }

    fn next_input_key(&mut self, blocking: bool) -> Result<Option<KeyEvent>, String> {
        if let Some(key) = self.key_queue.pop_front() {
            return Ok(Some(key));
        }

        loop {
            let Some(key) = self.read_terminal_key(blocking)? else {
                return Ok(None);
            };

            if !self.record_key_trap(&key) {
                return Ok(Some(key));
            }
        }
    }

    fn random_next(&mut self) -> f64 {
        self.rng_state = self.rng_state.wrapping_mul(214013).wrapping_add(2531011) & 0x00ff_ffff;

        (self.rng_state as f64) / 16777216.0
    }

    fn random_value(&mut self, n: f64) -> Result<f64, String> {
        if !n.is_finite() {
            return Err("Illegal function call".into());
        }

        // RND(0): 기존 난수 반환
        if n == 0.0 {
            return Ok((self.rng_state as f64) / 16777216.0);
        }

        // RND(음수): 시드 재설정
        if n < 0.0 {
            let value = n.abs() as f32;

            if !value.is_finite() {
                return Err("Overflow".into());
            }

            let bits = value.to_bits();

            self.rng_state = (bits & 0x007f_ffff) | 0x0080_0000;
        }

        // RND(양수): 새 난수 생성
        Ok(self.random_next())
    }

    fn call_builtin(&mut self, id: usize, argc: usize) -> Result<(), String> {
        let &(name, min, max) = crate::builtins::FUNCTIONS
            .get(id)
            .ok_or("Invalid builtin function")?;

        if argc < min || argc > max {
            return Err("Wrong number of arguments".into());
        }

        if name == "FRE" {
            // 숫자 또는 문자열 인자를 모두 허용
            self.pop()?;
            let free = self.free_memory();
            self.stack.push(Value::Number(free));

            return Ok(());
        }

        if matches!(name, "EOF" | "LOF" | "LOC") {
            let number = self.pop_file_number()?;

            let result = match name {
                "EOF" => {
                    if self.files.eof(number)? { -1.0 } else { 0.0 }
                }
                "LOF" => { self.files.lof(number)? as f64 }
                "LOC" => { self.files.loc(number)? as f64 }
                _ => unreachable!(),
            };

            self.stack.push(Value::Number(result));

            return Ok(());
        }

        if name == "PEEK" {
            let offset = self.pop_memory_word()?;
            let address = self.memory_address(offset);
            let value = self.memory[address];

            self.stack.push(Value::Number(value as f64));

            return Ok(());
        }

        let mut args = Vec::new();

        for _ in 0..argc {
            args.push(self.pop_number()?);
        }

        args.reverse();

        let result = match name {
            "RND" => {
                let n = args.first().copied().unwrap_or(1.0);

                self.random_value(n)?
            }

            "TIMER" => self.clock_seconds(),

            "POS" => {
                // print_col은 0부터 시작
                (self.print_col as f64) + 1.0
            }

            "CSRLIN" => { self.screen_row as f64 }

            "ERR" => { self.last_error_code as f64 }

            "ERL" => { self.last_error_line as f64 }

            // 일반 수학 함수
            _ => {
                let x = args.first().copied().ok_or("Missing argument")?;

                crate::builtins::math(name, x)?
            }
        };

        self.stack.push(Value::Number(result));

        Ok(())
    }

    fn pop_integer(&mut self) -> Result<i16, String> {
        Self::number_to_integer(self.pop_number()?)
    }

    fn number_to_integer(value: f64) -> Result<i16, String> {
        let n = value.round();

        if !n.is_finite() || !(-32768.0..=32767.0).contains(&n) {
            return Err("Overflow".into());
        }

        Ok(n as i16)
    }
    fn call_user_function(
        &mut self,
        slot: usize,
        argc: usize,
        call_site: usize
    ) -> Result<(), String> {
        let definition = self.fn_defined
            .get(slot)
            .copied()
            .flatten()
            .ok_or("Undefined user function")?;

        let function = self.chunk.functions.get(definition).ok_or("invalid function definition")?;

        // 기존 DEF FN만 재귀 호출 금지
        if !function.modern && self.fn_stack.iter().any(|f| f.slot == slot) {
            return Err("Illegal function call: recursive DEF FN".into());
        }

        if self.fn_stack.len() >= 128 {
            return Err("Out of memory: function stack overflow".into());
        }

        if argc != function.params.len() {
            return Err("Wrong number of function arguments".into());
        }

        let stack_base = self.stack.len().checked_sub(argc).ok_or("stack underflow")?;

        let mut args = self.stack
            .split_off(stack_base)
            .into_iter()
            .zip(function.params.iter().copied())
            .map(|(value, kind)| kind.coerce(value))
            .collect::<Result<Vec<Value>, String>>()?;

        // 매개변수 이후의 지역 변수 초기화
        args.extend(
            function.local_types
                .iter()
                .skip(argc)
                .map(|kind| kind.default_value())
        );

        let entry = function.entry;

        self.fn_stack.push(FnFrame {
            slot,
            return_ip: self.ip,
            call_site,
            stack_base,
            args,
            local_types: function.local_types.clone(),
            result_type: function.result_type,
            modern: function.modern,
            returns_value: function.returns_value,
        });

        self.jump(entry)
    }

    fn return_user_function(&mut self) -> Result<(), String> {
        let (stack_base, result_type, returns_value) = self.fn_stack
            .last()
            .map(|f| { (f.stack_base, f.result_type, f.returns_value) })
            .ok_or("RETURN without function call")?;

        if self.stack.len() != stack_base + (returns_value as usize) {
            return Err("invalid function stack".into());
        }

        let result = if returns_value { Some(result_type.coerce(self.pop()?)?) } else { None };
        let frame = self.fn_stack.pop().ok_or("missing function frame")?;

        if let Some(result) = result {
            self.stack.push(result);
        }

        self.jump(frame.return_ip)
    }

    fn pop_graphics_int(&mut self) -> Result<i32, String> {
        let n = self.pop_number()?.round();

        if !n.is_finite() || !(-32768.0..=32767.0).contains(&n) {
            return Err("Overflow".into());
        }

        Ok(n as i32)
    }

    fn screen_mode(&mut self, mask: usize) -> Result<(), String> {
        let mut args = [None; 4];

        // 스택이므로 뒤에서부터 꺼냄
        for index in (0..4).rev() {
            if (mask & (1 << index)) != 0 {
                args[index] = Some(self.pop_graphics_int()?);
            }
        }

        let mode = args[0].ok_or("illegal screen mode")?;

        if let Some(color_switch) = args[1] {
            if !(0..=1).contains(&color_switch) {
                return Err("illegal screen color switch".into());
            }
        }

        match mode {
            0 => {
                if args[2].unwrap_or(0) != 0 || args[3].unwrap_or(0) != 0 {
                    return Err("illegal screen page".into());
                }

                // 그래픽 창 제거
                self.graphics = None;
            }

            1 | 7 => {
                let current = self.graphics.as_ref().filter(|g| g.mode == mode);
                let active = args[2].unwrap_or(current.map_or(0, |g| g.active_page as i32));
                let visible = args[3].unwrap_or(current.map_or(0, |g| g.visible_page as i32));
                let pages = if mode == 1 { 1 } else { PAGE_COUNT };

                if !(0..pages as i32).contains(&active) || !(0..pages as i32).contains(&visible) {
                    return Err("illegal screen page".into());
                }

                if self.graphics.is_none() {
                    self.graphics = Some(Graphics::new()?);
                }

                let graphics = self.graphics.as_mut().ok_or("graphics unavailable")?;
                graphics.set_mode(mode);
                graphics.active_page = active as usize;
                graphics.visible_page = visible as usize;
                graphics.present()?;
            }

            _ => {
                return Err(format!("illegal screen mode {mode}"));
            }
        }

        self.text_width = if mode == 1 || mode == 7 { TEXT_COLS } else { 80 };
        self.print_col = 0;
        self.screen_row = 1;

        if let Some(graphics) = self.graphics.as_mut() {
            graphics.key_labels = self.key_labels;
        }

        Ok(())
    }

    fn sprite_address(&mut self, operand: usize) -> Result<(usize, usize), String> {
        let slot = operand >> 4;
        let indexed = (operand & 8) != 0;
        let indices = if indexed { Some(self.pop_array_indices()?) } else { None };
        let name = self.chunk.arrays.get(slot).ok_or("invalid array slot")?;

        // 문자열 배열은 사용 불가
        if matches!(BasicType::stored(name), BasicType::Text | BasicType::Boolean) {
            return Err("Type mismatch".into());
        }

        let array = self.arrays.get(slot).and_then(Option::as_ref).ok_or("array not dimensioned")?;

        let offset = if let Some(indices) = indices { array.offset(&indices)? } else { 0 };

        Ok((slot, offset))
    }

    fn sprite_word(value: &Value) -> Result<i16, String> {
        match value {
            Value::Number(n) if
                n.is_finite() &&
                n.fract() == 0.0 &&
                (-32768.0..=32767.0).contains(n)
            => {
                Ok(*n as i16)
            }

            _ => { Err("invalid sprite array data".into()) }
        }
    }

    fn read_sprite_words(&self, slot: usize, offset: usize) -> Result<Vec<i16>, String> {
        let array = self.arrays.get(slot).and_then(Option::as_ref).ok_or("array not dimensioned")?;
        let values = array.values.get(offset..).ok_or("subscript out of range")?;

        if values.len() < 2 {
            return Err("sprite array too small".into());
        }

        let header = [Self::sprite_word(&values[0])?, Self::sprite_word(&values[1])?];
        let bpp = self.graphics
            .as_ref()
            .ok_or("illegal function call: graphics required")?
            .sprite_bits_per_pixel();
        let (_, _, required) = sprite_layout(&header, bpp)?;

        if values.len() < required {
            return Err("sprite array too small".into());
        }

        values[..required].iter().map(Self::sprite_word).collect()
    }

    fn graphics_newline(&mut self) {
        self.print_col = 0;

        if self.screen_row < TEXT_ROWS {
            self.screen_row += 1;
        } else if let Some(graphics) = self.graphics.as_mut() {
            graphics.scroll_text();
        }
    }

    fn write_graphics_text(&mut self, text: &str) -> Result<(), String> {
        for ch in text.chars() {
            match ch {
                '\n' => {
                    self.graphics_newline();
                }
                '\r' => {
                    self.print_col = 0;
                }
                '\t' => {
                    let target = (self.print_col / 14 + 1) * 14;

                    if target >= self.text_width {
                        self.graphics_newline();
                    } else {
                        self.print_col = target;
                    }
                }

                _ => {
                    if self.print_col >= self.text_width {
                        self.graphics_newline();
                    }

                    let graphics = self.graphics.as_mut().ok_or("graphics unavailable")?;

                    graphics.draw_char(self.print_col, self.screen_row.saturating_sub(1), ch);

                    self.print_col += 1;

                    if self.print_col >= self.text_width {
                        self.graphics_newline();
                    }
                }
            }
        }

        Ok(())
    }

    fn read_graphics_line(&mut self, out: &mut impl Write) -> Result<String, String> {
        let mut result = String::new();

        if self.print_col + 1 >= self.text_width {
            self.graphics_newline();
        }

        let start_col = self.print_col;

        loop {
            let Some(key) = self.next_input_key(true)? else {
                continue;
            };

            match key.code {
                KeyCode::Enter => {
                    self.write_text(out, "\n")?;

                    return Ok(result);
                }
                KeyCode::Esc => {
                    return Err("Interrupted".into());
                }
                KeyCode::Backspace => {
                    if result.pop().is_some() && self.print_col > start_col {
                        self.print_col -= 1;

                        if let Some(graphics) = self.graphics.as_mut() {
                            graphics.draw_char(self.print_col, self.screen_row - 1, ' ');
                        }
                    }
                }
                KeyCode::Char(ch) => {
                    if !ch.is_control() && self.print_col + 1 < self.text_width {
                        result.push(ch);

                        self.write_text(out, &ch.to_string())?;
                    }
                }
                _ => {}
            }
        }
    }

    fn scan_code(code: KeyCode) -> Option<u8> {
        match code {
            KeyCode::Esc => Some(0x01),
            KeyCode::Backspace => Some(0x0e),
            KeyCode::Tab => Some(0x0f),
            KeyCode::Enter => Some(0x1c),

            KeyCode::Char(' ') => Some(0x39),

            KeyCode::Home => Some(0x47),
            KeyCode::PageUp => Some(0x49),
            KeyCode::End => Some(0x4f),
            KeyCode::PageDown => Some(0x51),
            KeyCode::Delete => Some(0x53),

            KeyCode::Char(c) => {
                let c = c.to_ascii_lowercase();

                if c.is_ascii_lowercase() {
                    const SCANS: [u8; 26] = [
                        0x1e, 0x30, 0x2e, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26,
                        0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1f, 0x14, 0x16, 0x2f, 0x11, 0x2d,
                        0x15, 0x2c,
                    ];

                    Some(SCANS[((c as u8) - b'a') as usize])
                } else if c == '0' {
                    Some(0x0b)
                } else if ('1'..='9').contains(&c) {
                    Some((c as u8) - b'1' + 2)
                } else {
                    None
                }
            }

            _ => None,
        }
    }

    fn free_memory(&self) -> f64 {
        const MEMORY_BUDGET: usize = 16 * 1024 * 1024;
        let value_size = std::mem::size_of::<Value>();
        let mut used = self.chunk.code.len();

        for value in &self.globals {
            used += value_size;

            if let Value::Text(text) = value {
                used += text.capacity();
            }
        }

        for array in self.arrays.iter().flatten() {
            used += array.values.len() * value_size;

            for value in &array.values {
                if let Value::Text(text) = value {
                    used += text.capacity();
                }
            }
        }

        MEMORY_BUDGET.saturating_sub(used) as f64
    }

    fn pop_file_number(&mut self) -> Result<u8, String> {
        file_number(self.pop_number()?)
    }

    fn file_number_at(&self, depth: usize) -> Result<u8, String> {
        let index = self.stack
            .len()
            .checked_sub(depth + 1)
            .ok_or("stack underflow")?;

        match self.stack.get(index) {
            Some(Value::Number(n)) => file_number(*n),

            _ => Err("Bad file number".into()),
        }
    }

    fn pop_text(&mut self) -> Result<String, String> {
        match self.pop()? {
            Value::Text(text) => Ok(text),

            _ => Err("Type mismatch".into()),
        }
    }

    fn pop_graphics_color(&mut self) -> Result<usize, String> {
        let max = self.graphics.as_ref().map_or(15, |g| g.max_color());

        self.pop_color(max)
    }

    fn pop_memory_word(&mut self) -> Result<u16, String> {
        let n = self.pop_number()?.round();

        if !n.is_finite() || !(-32768.0..=65535.0).contains(&n) {
            return Err("Illegal function call".into());
        }

        Ok(n as i32 as u16)
    }

    fn memory_address(&self, offset: u16) -> usize {
        let address = (self.memory_segment as usize) * 16 + (offset as usize);

        address & 0xfffff
    }

    fn beep(&mut self, out: &mut impl Write) -> Result<(), String> {
        out.flush().map_err(|e| e.to_string())?;

        #[cfg(windows)]
        {
            // 800Hz, 150ms
            let success = unsafe { win_beep(800, 150) };

            if success != 0 {
                return Ok(());
            }
        }

        // 다른 운영체제 또는 Beep 실패 시 터미널 벨
        write!(out, "\x07").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;

        Ok(())
    }

    fn host_seconds() -> f64 {
        use chrono::Timelike;

        let now = chrono::Local::now();

        (now.num_seconds_from_midnight() as f64) + (now.nanosecond() as f64) / 1_000_000_000.0
    }

    fn clock_seconds(&self) -> f64 {
        (Self::host_seconds() + self.clock_offset).rem_euclid(86400.0)
    }

    fn time_string(&self) -> String {
        let seconds = self.clock_seconds() as u32;

        let hour = seconds / 3600;
        let minute = (seconds % 3600) / 60;
        let second = seconds % 60;

        format!("{hour:02}:{minute:02}:{second:02}")
    }

    fn set_time_string(&mut self, text: &str) -> Result<(), String> {
        let parts: Vec<&str> = text.trim().split(':').collect();

        if parts.len() != 2 && parts.len() != 3 {
            return Err("Illegal function call".into());
        }

        let hour = parts[0].parse::<u32>().map_err(|_| "Illegal function call")?;
        let minute = parts[1].parse::<u32>().map_err(|_| "Illegal function call")?;
        let second = if parts.len() == 3 {
            parts[2].parse::<u32>().map_err(|_| "Illegal function call")?
        } else {
            0
        };

        if hour > 23 || minute > 59 || second > 59 {
            return Err("Illegal function call".into());
        }

        let target = (hour * 3600 + minute * 60 + second) as f64;

        self.clock_offset = target - Self::host_seconds();

        Ok(())
    }

    fn comparison(&self, value: bool) -> Value {
        if self.chunk.modern { Value::Boolean(value) } else { Value::Number(bool_num(value)) }
    }

    fn set_record_field(
        chunk: &Chunk,
        target: &mut Value,
        path: &[u32],
        value: Value
    ) -> Result<(), String> {
        let (&index, rest) = path.split_first().ok_or("Empty record field path")?;

        let Value::Record { type_id, fields } = target else {
            return Err("Field assignment requires a record".into());
        };

        let record = chunk.records.get(*type_id as usize).ok_or("Invalid record type")?;
        let kind = record.fields.get(index as usize).ok_or("Invalid record field")?.kind;
        let field = fields.get_mut(index as usize).ok_or("Uninitialized record field")?;

        if rest.is_empty() {
            *field = kind.coerce(value)?;

            Ok(())
        } else {
            Self::set_record_field(chunk, field, rest, value)
        }
    }
}

fn bool_num(value: bool) -> f64 {
    if value { -1.0 } else { 0.0 }
}
