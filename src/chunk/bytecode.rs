use super::{BytecodeVersion, Chunk, Op, EXTENDED_PREFIX};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedInstruction {
    // Opcode
    pub op: Op,

    // 명령어 시작 주소
    pub start: usize,

    // Operand 시작 주소
    pub operand_offset: usize,

    // Operand 값
    pub operand: Option<u32>,

    // 다음 명령어 주소
    pub next: usize,
}

impl Chunk {
    // Opcode 기록
    pub fn emit(&mut self, op: Op, line: u32) {
        let id = op as u16;

        if id < u16::from(EXTENDED_PREFIX) {
            // 기존 1-byte Opcode
            self.code.push(id as u8);
            self.lines.push(line);
        } else {
            // Extended Opcode를 사용하면 V2로 업그레이드
            self.format_version = BytecodeVersion::V2;
            // Prefix + 16-bit Opcode
            self.code.push(EXTENDED_PREFIX);
            self.code.extend_from_slice(&id.to_le_bytes());
            self.lines.extend([line; 3]);
        }
    }

    // Opcode + Operand 기록
    pub fn emit_arg(&mut self, op: Op, arg: u32, line: u32) -> usize {
        self.emit(op, line);
        let offset = self.code.len();
        self.code.extend_from_slice(&arg.to_le_bytes());
        self.lines.extend([line; 4]);
        offset
    }

    // Jump Operand 수정
    pub fn patch(&mut self, offset: usize, target: u32) {
        self.code[offset..offset + 4].copy_from_slice(&target.to_le_bytes());
    }

    // Operand 읽기
    pub fn read_arg(&self, offset: usize) -> Result<u32, String> {
        let end = offset.checked_add(4).ok_or("truncated operand")?;

        let bytes: [u8; 4] = self
            .code
            .get(offset..end)
            .ok_or("truncated operand")?
            .try_into()
            .map_err(|_| "truncated operand")?;

        Ok(u32::from_le_bytes(bytes))
    }

    // 가변 길이 명령어 디코더
    pub fn decode_at(&self, start: usize) -> Result<DecodedInstruction, String> {
        let first = *self
            .code
            .get(start)
            .ok_or("instruction pointer out of bounds")?;
        let (id, width) = if first == EXTENDED_PREFIX {
            if self.format_version == BytecodeVersion::V1 {
                return Err("unknown opcode 255".into());
            }

            let bytes = self
                .code
                .get(start..start + 3)
                .ok_or("truncated extended opcode")?;
            let id = u16::from_le_bytes([bytes[1], bytes[2]]);

            // 일반 Opcode를 확장 방식으로
            // 중복 인코딩하는 것 방지
            if id < 256 {
                return Err("Invalid extended opcode ID".into());
            }

            (id, 3)
        } else {
            (u16::from(first), 1)
        };

        let op = Op::decode(id)?;
        let operand_offset = start + width;
        let operand = if op.has_operand() {
            Some(self.read_arg(operand_offset)?)
        } else {
            None
        };
        let next = operand_offset + (if operand.is_some() { 4 } else { 0 });

        Ok(DecodedInstruction {
            op,
            start,
            operand_offset,
            operand,
            next,
        })
    }

    // 전체 Bytecode 명령어 경계 계산
    pub fn instruction_starts(&self) -> Result<Vec<bool>, String> {
        let mut starts = vec![false; self.code.len()];
        let mut ip = 0;

        while ip < self.code.len() {
            starts[ip] = true;

            let instruction = self.decode_at(ip).map_err(|e| format!("byte {ip}: {e}"))?;

            ip = instruction.next;
        }

        Ok(starts)
    }
}
