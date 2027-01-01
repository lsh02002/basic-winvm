mod token;
mod lexer;
mod numbers;
mod words;
mod strings;
mod legacy;

#[cfg(test)]
mod tests;

pub use self::token::Token;
pub use self::lexer::scan;
pub use self::legacy::scan_legacy;
