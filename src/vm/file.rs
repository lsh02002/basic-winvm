// BASIC file I/O.
use super::{file_number, Op, Value, Vm, VmStatus, Write};

impl Vm {
    pub(super) fn execute_file(
        &mut self,
        opcode: Op,
        out: &mut impl Write,
    ) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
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
                                Value::Number(n) => n.to_string(),
                                Value::Boolean(v) => {
                                    if v {
                                        "True".into()
                                    } else {
                                        "False".into()
                                    }
                                }
                                Value::Record { .. } => {
                                    return Err(
                                        "WRITE requires a scalar value, not a record".into()
                                    );
                                }
                                Value::Object { .. }
                                | Value::Collection { .. }
                                | Value::Closure(_)
                                | Value::Task(_) => {
                                    return Err("WRITE requires a scalar value".into());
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
                            self.files
                                .write_text(number, &" ".repeat(target - current))?;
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
                    let number = normalized
                        .parse::<f64>()
                        .map_err(|_| "expected numeric input")?;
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
            _ => unreachable!("opcode routed to wrong file handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn pop_file_number(&mut self) -> Result<u8, String> {
        file_number(self.pop_number()?)
    }

    pub(super) fn file_number_at(&self, depth: usize) -> Result<u8, String> {
        let index = self
            .stack
            .len()
            .checked_sub(depth + 1)
            .ok_or("stack underflow")?;

        match self.stack.get(index) {
            Some(Value::Number(n)) => file_number(*n),

            _ => Err("Bad file number".into()),
        }
    }
}
