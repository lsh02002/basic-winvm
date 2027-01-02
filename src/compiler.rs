pub mod intellisense;
mod modern;

use crate::chunk::StatementSpan;
use crate::chunk::UserFunction;
use crate::string_functions::FUNCTIONS;
use crate::value::{BasicType, Value};
use crate::{
    chunk::{Chunk, Op},
    scanner::{scan_legacy, Token},
};
use std::collections::{BTreeMap, HashMap};

pub use modern::compile;
use modern::Modern;

mod modules;
pub use modules::{compile_file, compile_file_diagnostic, CompileDiagnostic};

mod console;
mod control_flow;
mod core;
mod data;
mod database;
mod expression;
mod file;
mod functions;
mod graphics;
mod legacy;
mod multi_window;
mod statement;
mod system;
mod variables;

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
