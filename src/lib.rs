pub mod builtins;
pub mod chunk;
pub mod compiler;
mod components;
pub mod database;
pub mod editor;
pub mod fileio;
pub mod graphics;
pub mod gui;
pub mod music;
pub mod package;
pub mod scanner;
pub mod string_functions;
pub mod value;
pub mod vm;

pub fn interpret(source: &str, out: &mut impl std::io::Write) -> Result<(), String> {
    let chunk = compiler::compile(source)?;
    vm::Vm::new(&chunk).run(out)
}
