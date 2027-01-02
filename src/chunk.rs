use crate::value::{BasicType, Value};

mod bytecode;
mod constants;
mod disassemble;
mod format;
mod metadata;
mod opcode;
mod program;
mod types;

#[cfg(test)]
mod tests;

pub use self::metadata::{
    EventBinding, EventDefinition, RecordField, RecordType, StatementSpan, TryRegion, UserFunction,
};
pub use self::opcode::Op;
pub(crate) use program::MAX_PROGRAM;
pub use program::{decode_program, encode_program};

pub use self::format::{
    BytecodeVersion, BYTECODE_HEADER_LEN, BYTECODE_MAGIC, CURRENT_BYTECODE_VERSION, EXTENDED_PREFIX,
};

pub use self::bytecode::DecodedInstruction;

#[derive(Debug, Default, Clone)]
pub struct Chunk {
    pub format_version: BytecodeVersion,

    pub code: Vec<u8>,
    pub constants: Vec<f64>,
    pub globals: Vec<String>,
    pub strings: Vec<String>,
    // One BASIC source line number per byte, for runtime diagnostics.
    pub lines: Vec<u32>,
    pub source_lines: Vec<(u32, String)>,
    pub data: Vec<Value>,
    pub arrays: Vec<String>,
    pub on_tables: Vec<(u32, Vec<u32>)>,
    pub statements: Vec<StatementSpan>,
    pub array_base: usize,
    pub function_names: Vec<String>,
    pub functions: Vec<UserFunction>,
    pub line_addresses: std::collections::HashMap<u32, u32>,
    pub modern: bool,

    pub global_types: Vec<BasicType>,
    pub records: Vec<RecordType>,
    pub field_paths: Vec<Vec<u32>>,
    pub class_ids: Vec<u32>,
    pub method_slots: Vec<usize>,

    pub events: Vec<EventDefinition>,
    pub event_bindings: Vec<EventBinding>,
    pub try_regions: Vec<TryRegion>,

    pub closure_captures: std::collections::HashMap<usize, usize>,

    pub async_slots: Vec<usize>,
    // Debug metadata only; opcode encoding is unchanged.
    pub debug_origins: Vec<(std::path::PathBuf, usize)>,
    pub debug_local_names: std::collections::HashMap<usize, Vec<String>>,
    pub debug_global_names: std::collections::HashMap<usize, String>,
}
