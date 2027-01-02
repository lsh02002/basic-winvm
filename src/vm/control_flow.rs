// Jumps, loops, GOSUB and VM control status.
use super::{bool_num, KeyMode, Op, ReturnFrame, Value, Vm, VmStatus};

impl Vm {
    pub(super) fn execute_control_flow(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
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

            Tron => {
                self.trace_enabled = true;
            }

            Troff => {
                self.trace_enabled = false;
            }

            op @ (OnGoto | OnGosub) => {
                let table = self.arg()?;
                let value = self.pop_number()?.round();

                if !value.is_finite() || !(0.0..=255.0).contains(&value) {
                    return Err("Illegal function call".into());
                }

                let index = value as usize;
                let (_, targets) = self
                    .chunk
                    .on_tables
                    .get(table)
                    .ok_or("invalid ON jump table")?;

                if index > 0 {
                    if let Some(&line) = targets.get(index - 1) {
                        // 실행 시점에 선택된 행번호의 주소 검색
                        let target = self
                            .chunk
                            .line_addresses
                            .get(&line)
                            .copied()
                            .ok_or_else(|| format!("undefined target {line}"))?;

                        if op == OnGosub {
                            self.gosub(target as usize)?;
                        } else {
                            self.jump(target as usize)?;
                        }
                    }
                }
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

            Stop => {
                return Ok(VmStatus::Stopped);
            }

            Halt => {
                return Ok(VmStatus::Halted);
            }

            System => {
                return Ok(VmStatus::SystemExit);
            }
            _ => unreachable!("opcode routed to wrong control_flow handler"),
        }
        Ok(VmStatus::Running)
    }

    pub fn set_trace(&mut self, enabled: bool) {
        self.trace_enabled = enabled;
    }

    pub fn trace_enabled(&self) -> bool {
        self.trace_enabled
    }

    pub(super) fn gosub(&mut self, target: usize) -> Result<(), String> {
        let return_ip = self.ip;

        self.jump(target)?;

        self.return_stack.push(ReturnFrame {
            ip: return_ip,
            key: None,
        });

        Ok(())
    }
}
