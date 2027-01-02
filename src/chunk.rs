use crate::value::{ BasicType, Value };

mod opcode;
mod metadata;
mod bytecode;
mod constants;
mod disassemble;
mod types;

#[cfg(test)]
mod tests;

pub use self::opcode::Op;
pub use self::metadata::{
    RecordField,
    RecordType,
    StatementSpan,
    UserFunction,
    EventDefinition,
    EventBinding,
    TryRegion,
};

#[derive(Debug, Default, Clone)]
pub struct Chunk {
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
}
