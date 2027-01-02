mod modern;

use std::collections::{ BTreeMap, HashMap };
use crate::{ chunk::{ Chunk, Op }, scanner::{ scan_legacy, Token } };
use crate::value::{ Value, BasicType };
use crate::string_functions::{ FUNCTIONS };
use crate::chunk::StatementSpan;
use crate::chunk::UserFunction;

use modern::Modern;
pub use modern::compile;

mod modules;
pub use modules::compile_file;

mod core;
mod variables;
mod control_flow;
mod console;
mod data;
mod functions;
mod system;
mod graphics;
mod file;
mod statement;
mod expression;
mod legacy;
mod database;

pub use legacy::compile_legacy;

struct Fixup {
    operand: usize,
    target: u32,
    line: u32,
}

struct ForLoop {
    variable: String,
    var_slot: u32,
    step_slot: u32,
    start: u32,
    exit_patch: usize,
}

struct WhileLoop {
    start: u32,
    exit_patch: usize,
    line: u32,
}

#[derive(Default)]
struct Compiler {
    chunk: Chunk,
    globals: HashMap<String, u32>,
    labels: HashMap<u32, u32>,
    fixups: Vec<Fixup>,
    tokens: Vec<Token>,
    pos: usize,
    line: u32,
    for_loops: Vec<ForLoop>,
    while_loops: Vec<WhileLoop>,
    data_labels: HashMap<u32, usize>,
    restore_fixups: Vec<Fixup>,
    default_types: [BasicType; 26],
    option_base_seen: bool,
    fn_params: Option<HashMap<String, u32>>,
    modern: Option<Modern>,
}

#[cfg(test)]
mod tests;
