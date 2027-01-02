use std::collections::BTreeMap;

mod arguments;
mod buffer;
mod renumber;
mod repl;
mod session;

#[cfg(test)]
mod tests;

pub use self::repl::repl;

#[derive(Default)]
pub struct Editor {
    pub lines: BTreeMap<u32, String>,
}
