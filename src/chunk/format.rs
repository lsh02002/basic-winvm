pub const EXTENDED_PREFIX: u8 = 0xff;

pub const BYTECODE_MAGIC: [u8; 4] = *b"BWVM";

pub const BYTECODE_HEADER_LEN: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u16)]
pub enum BytecodeVersion {
    V1 = 1,

    #[default]
    V2 = 2,
}

pub const CURRENT_BYTECODE_VERSION: BytecodeVersion = BytecodeVersion::V2;

impl BytecodeVersion {
    pub fn from_number(number: u16) -> Result<Self, String> {
        match number {
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),

            _ => Err(format!("Unsupported bytecode version {number}")),
        }
    }

    // Bytecode 파일 헤더 생성
    pub fn encode_header(self) -> [u8; BYTECODE_HEADER_LEN] {
        let [lo, hi] = (self as u16).to_le_bytes();

        [b'B', b'W', b'V', b'M', lo, hi]
    }

    // Bytecode 파일 헤더 분석
    pub fn decode_header(bytes: &[u8]) -> Result<Self, String> {
        let header = bytes
            .get(..BYTECODE_HEADER_LEN)
            .ok_or("truncated bytecode header")?;

        if &header[..4] != BYTECODE_MAGIC.as_slice() {
            return Err("Invalid bytecode magic".into());
        }

        let version = u16::from_le_bytes([header[4], header[5]]);

        Self::from_number(version)
    }
}
