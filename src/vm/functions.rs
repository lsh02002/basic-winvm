// Built-in functions, string functions and random numbers.
use super::{Op, Value, Vm, VmStatus};

impl Vm {
    pub(super) fn execute_functions(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            CallString => {
                let operand = self.arg()?;

                let id = operand >> 8;
                let argc = operand & 0xff;

                let start = self
                    .stack
                    .len()
                    .checked_sub(argc)
                    .ok_or("Stack underflow")?;
                let args = self.stack.split_off(start);
                let result = if crate::string_functions::FUNCTIONS
                    .get(id)
                    .is_some_and(|f| f.0 == "TIME$")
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
                    use std::time::{SystemTime, UNIX_EPOCH};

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
            _ => unreachable!("opcode routed to wrong functions handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn random_next(&mut self) -> f64 {
        self.rng_state = self.rng_state.wrapping_mul(214013).wrapping_add(2531011) & 0x00ff_ffff;

        (self.rng_state as f64) / 16777216.0
    }

    pub(super) fn random_value(&mut self, n: f64) -> Result<f64, String> {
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

    pub(super) fn call_builtin(&mut self, id: usize, argc: usize) -> Result<(), String> {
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
                    if self.files.eof(number)? {
                        -1.0
                    } else {
                        0.0
                    }
                }
                "LOF" => self.files.lof(number)? as f64,
                "LOC" => self.files.loc(number)? as f64,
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

            "CSRLIN" => self.screen_row as f64,

            "ERR" => self.last_error_code as f64,

            "ERL" => self.last_error_line as f64,

            // 일반 수학 함수
            _ => {
                let x = args.first().copied().ok_or("Missing argument")?;

                crate::builtins::math(name, x)?
            }
        };

        self.stack.push(Value::Number(result));

        Ok(())
    }
}
