use super::{Op, Value, Vm, VmStatus};

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

const LIMIT: usize = 512 * 1024;

static SAVE_ID: AtomicUsize = AtomicUsize::new(0);

fn source_path(text: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(text);

    if !path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("bas"))
    {
        return Err("Expected a .bas source file".into());
    }

    Ok(path)
}

fn read_source(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;

    let mut bytes = Vec::new();

    file.take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;

    if bytes.len() > LIMIT {
        return Err("Source exceeds 512 KiB".into());
    }

    let text = String::from_utf8(bytes).map_err(|_| "Source must be UTF-8")?;

    if text.contains('\0') {
        return Err("Source contains NUL".into());
    }

    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
}

fn write_source(path: &Path, text: &str) -> Result<(), String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");

    if text.len() > LIMIT || text.contains('\0') {
        return Err("Invalid source or source exceeds 512 KiB".into());
    }

    let name = format!(
        ".bwvm-{}-{}.tmp",
        std::process::id(),
        SAVE_ID.fetch_add(1, Ordering::Relaxed)
    );

    let temp = path.with_file_name(name);

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;

    let written = file
        .write_all(text.as_bytes())
        .and_then(|_| file.sync_all());

    drop(file);

    let result = written.and_then(|_| fs::rename(&temp, path));

    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(e.to_string());
    }

    Ok(())
}

impl Vm {
    pub(super) fn execute_studio(&mut self, op: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("Studio commands require the main task".into());
        }

        match op {
            Op::StudioReadSource => {
                let path = source_path(&self.pop_text()?)?;
                let text = read_source(&path)?;

                self.stack.push(Value::Text(text));
            }

            Op::StudioWriteSource => {
                let text = self.pop_text()?;
                let path = source_path(&self.pop_text()?)?;

                write_source(&path, &text)?;
            }

            Op::StudioCheckFile => {
                let path = source_path(&self.pop_text()?)?;

                let message = crate::compiler::compile_file(&path)
                    .err()
                    .unwrap_or_default();

                self.stack.push(Value::Text(message));
            }

            Op::StudioRunFile => {
                let path = source_path(&self.pop_text()?)?;

                let path = fs::canonicalize(path).map_err(|e| e.to_string())?;

                // 실행 전에 컴파일 오류 검사
                crate::compiler::compile_file(&path)?;

                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;

                    let exe = std::env::current_exe().map_err(|e| e.to_string())?;

                    let child = std::process::Command::new(exe)
                        .arg(path)
                        .creation_flags(0x10)
                        .spawn()
                        .map_err(|e| e.to_string())?;

                    self.stack.push(Value::Number(child.id() as f64));
                }

                #[cfg(not(windows))]
                return Err("Studio Run requires Windows".into());
            }

            Op::GuiBasicHighlight | Op::GuiEditorPosition => {
                #[cfg(windows)]
                {
                    let n = self.pop_number()?;

                    if !n.is_finite() || n.fract() != 0.0 || !(1.0..=32767.0).contains(&n) {
                        return Err("Invalid editor control ID".into());
                    }

                    let id = n as u16;

                    if op == Op::GuiBasicHighlight {
                        self.gui.basic_highlight(id)?;
                    } else {
                        let pos = self.gui.editor_position(id)?;

                        self.stack.push(Value::Text(pos));
                    }
                }

                #[cfg(not(windows))]
                return Err("CodeEditor requires Windows".into());
            }

            _ => {
                return Err("Invalid Studio opcode".into());
            }
        }

        Ok(VmStatus::Running)
    }
}
