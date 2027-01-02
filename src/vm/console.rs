// Console input and output, cursor, colors and printing.
use super::{BufRead, Op, Value, Vm, VmStatus, Write};

impl Vm {
    pub(super) fn execute_console(
        &mut self,
        opcode: Op,
        input: &mut impl BufRead,
        out: &mut impl Write,
    ) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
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

                let start = self
                    .stack
                    .len()
                    .checked_sub(argc)
                    .ok_or("stack underflow")?;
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

                let value = self
                    .chunk
                    .strings
                    .get(index)
                    .ok_or("invalid string index")?
                    .clone();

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
                let bg = if (mask & 0b10) != 0 {
                    Some(self.pop_color(7)?)
                } else {
                    None
                };

                let fg = if (mask & 0b01) != 0 {
                    Some(self.pop_color(31)?)
                } else {
                    None
                };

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
            _ => unreachable!("opcode routed to wrong console handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn write_text(&mut self, out: &mut impl Write, text: &str) -> Result<(), String> {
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

    pub(super) fn pop_screen_position(&mut self, max: u32) -> Result<u32, String> {
        let value = self.pop_number()?;

        if !value.is_finite() || value.fract() != 0.0 || value < 1.0 || value > (max as f64) {
            return Err("illegal screen position".into());
        }

        Ok(value as u32)
    }

    pub(super) fn pop_color(&mut self, max: usize) -> Result<usize, String> {
        let value = self.pop_number()?;

        if !value.is_finite() || value.fract() != 0.0 || value < 0.0 || value > (max as f64) {
            return Err("illegal color value".into());
        }

        Ok(value as usize)
    }
}
