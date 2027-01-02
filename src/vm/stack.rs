// Stack operations, constants and global storage.
use super::{Op, Value, Vm, VmStatus};

impl Vm {
    pub(super) fn execute_stack(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            Constant => {
                let index = self.arg()?;

                let value = *self
                    .chunk
                    .constants
                    .get(index)
                    .ok_or("invalid constant index")?;

                self.stack.push(Value::Number(value));
            }

            StringConstant => {
                let index = self.arg()?;

                let value = self
                    .chunk
                    .strings
                    .get(index)
                    .ok_or("invalid string index")?
                    .clone();

                self.stack.push(Value::Text(value));
            }

            GetGlobal => {
                let index = self.arg()?;

                let value = self
                    .globals
                    .get(index)
                    .ok_or("invalid global index")?
                    .clone();

                self.stack.push(value);
            }

            SetGlobal => {
                let index = self.arg()?;
                let value = self.pop()?;

                let kind = self
                    .chunk
                    .global_type(index)
                    .ok_or("Invalid global index")?;
                let value = kind.coerce(value)?;

                *self.globals.get_mut(index).ok_or("Invalid global index")? = value;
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

            PushInt => {
                let value = self.arg()? as u32 as i32;
                self.stack.push(Value::Number(value as f64));
            }
            _ => unreachable!("opcode routed to wrong stack handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn pop(&mut self) -> Result<Value, String> {
        self.stack.pop().ok_or_else(|| "stack underflow".into())
    }

    pub(super) fn pop_number(&mut self) -> Result<f64, String> {
        match self.pop()? {
            Value::Number(n) => Ok(n),
            _ => Err("expected number".into()),
        }
    }

    pub(super) fn arg(&mut self) -> Result<usize, String> {
        let result = self.chunk.read_arg(self.ip)? as usize;
        self.ip += 4;
        Ok(result)
    }

    pub(super) fn jump(&mut self, target: usize) -> Result<(), String> {
        if target >= self.chunk.code.len() {
            return Err("jump out of bounds".into());
        }

        let starts = self.instruction_starts.as_ref().map_err(|e| e.clone())?;

        if !starts.get(target).copied().unwrap_or(false) {
            return Err("jump target is not an instruction boundary".into());
        }

        self.ip = target;

        Ok(())
    }

    pub(super) fn pop_text(&mut self) -> Result<String, String> {
        match self.pop()? {
            Value::Text(text) => Ok(text),

            _ => Err("Type mismatch".into()),
        }
    }
}
