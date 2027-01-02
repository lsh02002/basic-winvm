pub mod chunk;
pub mod value;
pub mod scanner;
pub mod compiler;
pub mod editor;
pub mod string_functions;
pub mod builtins;
pub mod graphics;
pub mod fileio;
pub mod music;
pub mod vm;
pub mod gui;
pub mod database;

pub fn interpret(source: &str, out: &mut impl std::io::Write) -> Result<(), String> {
    let chunk = compiler::compile(source)?;
    vm::Vm::new(&chunk).run(out)
}
