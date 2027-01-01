// Arithmetic, comparison and Boolean/integer logic.
use super::{ Vm, VmStatus, Op, Value, bool_num };

impl Vm {
    pub(super) fn execute_arithmetic(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            Neg => {
                let value = self.pop_number()?;
                self.stack.push(Value::Number(-value));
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
            _ => unreachable!("opcode routed to wrong arithmetic handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn pop_integer(&mut self) -> Result<i16, String> {
        Self::number_to_integer(self.pop_number()?)
    }

    pub(super) fn number_to_integer(value: f64) -> Result<i16, String> {
        let n = value.round();

        if !n.is_finite() || !(-32768.0..=32767.0).contains(&n) {
            return Err("Overflow".into());
        }

        Ok(n as i16)
    }

    pub(super) fn comparison(&self, value: bool) -> Value {
        if self.chunk.modern { Value::Boolean(value) } else { Value::Number(bool_num(value)) }
    }
}
