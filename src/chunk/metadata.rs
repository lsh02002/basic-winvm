use crate::value::BasicType;

#[derive(Debug, Clone)]
pub struct StatementSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
pub struct UserFunction {
    pub slot: usize,
    pub entry: usize,
    pub params: Vec<BasicType>,
    pub result_type: BasicType,
    pub local_types: Vec<BasicType>,
    pub modern: bool,
    pub returns_value: bool,
}

#[derive(Debug, Clone)]
pub struct RecordField {
    pub name: String,
    pub kind: BasicType,
}

#[derive(Debug, Clone)]
pub struct RecordType {
    pub name: String,
    pub fields: Vec<RecordField>,

    pub cells: usize,
    pub depth: usize,
}

#[derive(Debug, Clone)]
pub struct EventDefinition {
    pub class_id: u32,
    pub name: String,
    pub params: Vec<BasicType>,
}

#[derive(Debug, Clone)]
pub struct EventBinding {
    pub event_id: u32,
    pub handler_slot: usize,
    pub line: u32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TryRegion {
    pub catch_ip: Option<u32>,
    pub finally_ip: Option<u32>,
    pub end_ip: u32,
}
