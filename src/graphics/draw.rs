use super::Graphics;

impl Graphics {
    pub fn draw_macro(&mut self, source: &str) -> Result<(), String> {
        let source = source.to_ascii_uppercase();

        let mut chars = source.chars().peekable();

        let mut blank = false;
        let mut no_update = false;

        while let Some(command) = chars.next() {
            if command.is_whitespace() || command == ';' {
                continue;
            }
            match command {
                'B' => {
                    blank = true;
                    continue;
                }
                'N' => {
                    no_update = true;
                    continue;
                }
                _ => {}
            }

            let mut number = String::new();

            while chars.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                number.push(chars.next().unwrap());
            }

            let n = if number.is_empty() {
                1
            } else {
                number.parse::<i32>().map_err(|_| "invalid DRAW argument")?
            };

            if !(0..=32767).contains(&n) {
                return Err("Overflow".into());
            }

            if command == 'C' {
                if n > 15 {
                    return Err("Illegal function call".into());
                }

                self.foreground = n as u8;

                continue;
            }

            let (dx, dy) = match command {
                'U' => (0, -n),
                'D' => (0, n),
                'L' => (-n, 0),
                'R' => (n, 0),

                'E' => (n, -n),
                'F' => (n, n),
                'G' => (-n, n),
                'H' => (-n, -n),

                _ => {
                    return Err(format!("unsupported DRAW command {command}"));
                }
            };

            let from = self.last_point;

            let to = (from.0 + dx, from.1 + dy);

            if !(-32768..=32767).contains(&to.0) || !(-32768..=32767).contains(&to.1) {
                return Err("Overflow".into());
            }

            if !blank {
                let mut style = 0xffff;

                self.line(from.0, from.1, to.0, to.1, self.foreground, &mut style);
            }

            self.last_point = if no_update { from } else { to };

            blank = false;
            no_update = false;
        }

        Ok(())
    }
}
