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
