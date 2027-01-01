use std::collections::BTreeMap;

mod buffer;
mod arguments;
mod renumber;
mod session;
mod repl;

#[cfg(test)]
mod tests;

pub use self::repl::repl;

#[derive(Default)]
pub struct Editor {
    pub lines: BTreeMap<u32, String>,
}
