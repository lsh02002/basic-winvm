// Graphics instructions, sprites and graphical text.
use super::{
    sprite_layout, BasicType, Graphics, KeyCode, Op, PutMode, Value, Vm, VmStatus, Write,
    PAGE_COUNT, TEXT_COLS, TEXT_ROWS,
};

impl Vm {
    pub(super) fn execute_graphics(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            Screen => {
                let mask = self.arg()?;

                self.screen_mode(mask)?;
            }

            op @ (Pset | Preset) => {
                let has_color = self.arg()? != 0;
                let color = if has_color {
                    Some(self.pop_graphics_color()? as u8)
                } else {
                    None
                };
                let y = self.pop_graphics_int()?;
                let x = self.pop_graphics_int()?;
                let graphics = self
                    .graphics
                    .as_mut()
                    .ok_or("illegal function call: graphics required")?;
                let color = color.unwrap_or(if op == Pset {
                    graphics.foreground
                } else {
                    graphics.background
                });

                graphics.pset(x, y, color);
                graphics.last_point = (x, y);
            }

            Point => {
                let y = self.pop_graphics_int()?;
                let x = self.pop_graphics_int()?;
                let graphics = self
                    .graphics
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

                let graphics = self
                    .graphics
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
                let aspect = if (mask & 8) != 0 {
                    self.pop_number()?
                } else {
                    1.0
                };
                let end = if (mask & 4) != 0 {
                    self.pop_number()?
                } else {
                    std::f64::consts::TAU
                };
                let start = if (mask & 2) != 0 {
                    self.pop_number()?
                } else {
                    0.0
                };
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

                let graphics = self
                    .graphics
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

                let graphics = self
                    .graphics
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

                let graphics = self
                    .graphics
                    .as_mut()
                    .ok_or("illegal function call: graphics required")?;

                let words = graphics.get_sprite(x1, y1, x2, y2)?;

                let array = self
                    .arrays
                    .get_mut(slot)
                    .and_then(Option::as_mut)
                    .ok_or("array not dimensioned")?;

                let end = offset
                    .checked_add(words.len())
                    .ok_or("sprite array too small")?;

                let destination = array
                    .values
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
                let graphics = self
                    .graphics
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
                        (Value::Number(px), Value::Number(py)) => (*px as i32, *py as i32),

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
            _ => unreachable!("opcode routed to wrong graphics handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn pop_graphics_int(&mut self) -> Result<i32, String> {
        let n = self.pop_number()?.round();

        if !n.is_finite() || !(-32768.0..=32767.0).contains(&n) {
            return Err("Overflow".into());
        }

        Ok(n as i32)
    }

    pub(super) fn screen_mode(&mut self, mask: usize) -> Result<(), String> {
        let mut args = [None; 4];

        // 스택이므로 뒤에서부터 꺼냄
        for index in (0..4).rev() {
            if (mask & (1 << index)) != 0 {
                args[index] = Some(self.pop_graphics_int()?);
            }
        }

        let mode = args[0].ok_or("illegal screen mode")?;

        #[cfg(windows)]
        if mode != 0 && self.gui_window_count() != 0 {
            return Err("Cannot use SCREEN while GUI windows are open".into());
        }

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

        self.text_width = if mode == 1 || mode == 7 {
            TEXT_COLS
        } else {
            80
        };
        self.print_col = 0;
        self.screen_row = 1;

        if let Some(graphics) = self.graphics.as_mut() {
            graphics.key_labels = self.key_labels;
        }

        Ok(())
    }

    pub(super) fn sprite_address(&mut self, operand: usize) -> Result<(usize, usize), String> {
        let slot = operand >> 4;
        let indexed = (operand & 8) != 0;
        let indices = if indexed {
            Some(self.pop_array_indices()?)
        } else {
            None
        };
        let name = self.chunk.arrays.get(slot).ok_or("invalid array slot")?;

        // 문자열 배열은 사용 불가
        if matches!(
            BasicType::stored(name),
            BasicType::Text | BasicType::Boolean
        ) {
            return Err("Type mismatch".into());
        }

        let array = self
            .arrays
            .get(slot)
            .and_then(Option::as_ref)
            .ok_or("array not dimensioned")?;

        let offset = if let Some(indices) = indices {
            array.offset(&indices)?
        } else {
            0
        };

        Ok((slot, offset))
    }

    pub(super) fn sprite_word(value: &Value) -> Result<i16, String> {
        match value {
            Value::Number(n)
                if n.is_finite() && n.fract() == 0.0 && (-32768.0..=32767.0).contains(n) =>
            {
                Ok(*n as i16)
            }

            _ => Err("invalid sprite array data".into()),
        }
    }

    pub(super) fn read_sprite_words(&self, slot: usize, offset: usize) -> Result<Vec<i16>, String> {
        let array = self
            .arrays
            .get(slot)
            .and_then(Option::as_ref)
            .ok_or("array not dimensioned")?;
        let values = array.values.get(offset..).ok_or("subscript out of range")?;

        if values.len() < 2 {
            return Err("sprite array too small".into());
        }

        let header = [
            Self::sprite_word(&values[0])?,
            Self::sprite_word(&values[1])?,
        ];
        let bpp = self
            .graphics
            .as_ref()
            .ok_or("illegal function call: graphics required")?
            .sprite_bits_per_pixel();
        let (_, _, required) = sprite_layout(&header, bpp)?;

        if values.len() < required {
            return Err("sprite array too small".into());
        }

        values[..required].iter().map(Self::sprite_word).collect()
    }

    pub(super) fn graphics_newline(&mut self) {
        self.print_col = 0;

        if self.screen_row < TEXT_ROWS {
            self.screen_row += 1;
        } else if let Some(graphics) = self.graphics.as_mut() {
            graphics.scroll_text();
        }
    }

    pub(super) fn write_graphics_text(&mut self, text: &str) -> Result<(), String> {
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

    pub(super) fn read_graphics_line(&mut self, out: &mut impl Write) -> Result<String, String> {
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

    pub(super) fn pop_graphics_color(&mut self) -> Result<usize, String> {
        let max = self.graphics.as_ref().map_or(15, |g| g.max_color());

        self.pop_color(max)
    }
}
