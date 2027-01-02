use super::{Chunk, Op};

impl Chunk {
    pub fn disassemble(&self) -> Result<String, String> {
        use std::fmt::Write;
        let mut out = String::new();
        let mut ip = 0;
        while ip < self.code.len() {
            let instruction = self.decode_at(ip)?;
            let offset = instruction.start;
            let op = instruction.op;

            ip = instruction.next;
            write!(
                out,
                "{offset:04}  {:>5}  {op:?}",
                self.lines.get(offset).copied().unwrap_or(0)
            )
            .map_err(|e| e.to_string())?;
            if let Some(arg) = instruction.operand {
                write!(out, " {arg}").map_err(|e| e.to_string())?;
                match op {
                    Op::Constant => {
                        if let Some(value) = self.constants.get(arg as usize) {
                            write!(out, " ({value})").map_err(|e| e.to_string())?;
                        }
                    }
                    Op::GetGlobal | Op::SetGlobal => {
                        if let Some(name) = self.globals.get(arg as usize) {
                            write!(out, " ({name})").map_err(|e| e.to_string())?;
                        }
                    }
                    Op::PrintString | Op::StringConstant => {
                        if let Some(value) = self.strings.get(arg as usize) {
                            write!(out, " ({value:?})").map_err(|e| e.to_string())?;
                        }
                    }
                    _ => {}
                }
            }
            out.push('\n');
        }
        Ok(out)
    }
}
