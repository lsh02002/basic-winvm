use super::{Chunk, Op};

impl Chunk {
    pub fn emit(&mut self, op: Op, line: u32) {
        self.code.push(op as u8);
        self.lines.push(line);
    }

    // All operands are u32 little-endian: index or absolute byte offset.
    pub fn emit_arg(&mut self, op: Op, arg: u32, line: u32) -> usize {
        self.emit(op, line);
        let offset = self.code.len();
        self.code.extend_from_slice(&arg.to_le_bytes());
        self.lines.extend([line; 4]);
        offset
    }

    pub fn patch(&mut self, offset: usize, target: u32) {
        self.code[offset..offset + 4].copy_from_slice(&target.to_le_bytes());
    }

    pub fn read_arg(&self, offset: usize) -> Result<u32, String> {
        let bytes: [u8; 4] = self
            .code
            .get(offset..offset + 4)
            .ok_or("truncated operand")?
            .try_into()
            .map_err(|_| "truncated operand")?;
        Ok(u32::from_le_bytes(bytes))
    }
}
