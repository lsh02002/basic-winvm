use std::sync::Arc;

use crate::value::ClosureValue;

use super::{Op, Value, Vm, VmStatus};

impl Vm {
    pub(super) fn execute_closure(&mut self, opcode: Op) -> Result<VmStatus, String> {
        match opcode {
            Op::NullClosure => {
                self.stack.push(Value::Closure(None));
            }

            Op::MakeClosure => {
                let operand = self.arg()?;

                let slot = operand >> 8;
                let count = operand & 0xff;

                if self.chunk.closure_captures.get(&slot) != Some(&count) {
                    return Err("Invalid closure definition".into());
                }

                let start = self
                    .stack
                    .len()
                    .checked_sub(count)
                    .ok_or("stack underflow")?;

                let captures = self.stack.split_off(start);

                self.stack.push(Value::Closure(Some(Arc::new(ClosureValue {
                    slot,
                    captures,
                }))));
            }

            Op::CallClosure => {
                let call_site = self.instruction_start;

                let argc = self.arg()?;

                if argc > 255 {
                    return Err("Too many closure arguments".into());
                }

                let start = self
                    .stack
                    .len()
                    .checked_sub(argc + 1)
                    .ok_or("stack underflow")?;

                let args = self.stack.split_off(start + 1);

                let Value::Closure(closure) = self.pop()? else {
                    return Err("Expected Closure".into());
                };

                let closure = closure.ok_or("Closure variable not set")?;

                let hidden = *self
                    .chunk
                    .closure_captures
                    .get(&closure.slot)
                    .ok_or("Invalid closure definition")?;

                if hidden != closure.captures.len() {
                    return Err("Invalid closure environment".into());
                }

                let total = hidden + argc;

                let definition = self
                    .fn_defined
                    .get(closure.slot)
                    .copied()
                    .flatten()
                    .ok_or("Invalid closure definition")?;

                let function = self
                    .chunk
                    .functions
                    .get(definition)
                    .ok_or("Invalid closure definition")?;

                if function.params.len() != total {
                    return Err("Wrong number of closure arguments".into());
                }

                // 캡처된 변수 전달
                self.stack.extend(closure.captures.iter().cloned());

                // 일반 매개변수 전달
                self.stack.extend(args);

                // 기존 Call Frame을 사용하여 함수 호출
                self.call_user_function(closure.slot, total, call_site)?;
            }

            _ => {
                return Err("Invalid closure instruction".into());
            }
        }

        Ok(VmStatus::Running)
    }
}
