// Legacy memory operations and memory accounting.
use super::{ Vm, VmStatus, Op, Value, DEFAULT_SEGMENT };

impl Vm {
    pub(super) fn execute_memory(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            Poke => {
                let value = self.pop_number()?.round();

                if !value.is_finite() || !(0.0..=255.0).contains(&value) {
                    return Err("Illegal function call".into());
                }

                let offset = self.pop_memory_word()?;
                let address = self.memory_address(offset);

                self.memory[address] = value as u8;
            }

            DefSeg => {
                let mode = self.arg()?;

                if mode == 0 {
                    self.memory_segment = DEFAULT_SEGMENT;
                } else {
                    self.memory_segment = self.pop_memory_word()?;
                }
            }
            _ => unreachable!("opcode routed to wrong memory handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn free_memory(&self) -> f64 {
        const MEMORY_BUDGET: usize = 16 * 1024 * 1024;
        let value_size = std::mem::size_of::<Value>();
        let mut used = self.chunk.code.len();

        for value in &self.globals {
            used += value_size;

            if let Value::Text(text) = value {
                used += text.capacity();
            }
        }

        for array in self.arrays.iter().flatten() {
            used += array.values.len() * value_size;

            for value in &array.values {
                if let Value::Text(text) = value {
                    used += text.capacity();
                }
            }
        }

        MEMORY_BUDGET.saturating_sub(used) as f64
    }

    pub(super) fn pop_memory_word(&mut self) -> Result<u16, String> {
        let n = self.pop_number()?.round();

        if !n.is_finite() || !(-32768.0..=65535.0).contains(&n) {
            return Err("Illegal function call".into());
        }

        Ok(n as i32 as u16)
    }

    pub(super) fn memory_address(&self, offset: u16) -> usize {
        let address = (self.memory_segment as usize) * 16 + (offset as usize);

        address & 0xfffff
    }
}
