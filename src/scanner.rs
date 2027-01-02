mod legacy;
mod lexer;
mod numbers;
mod strings;
mod token;
mod words;

#[cfg(test)]
mod tests;

pub use self::legacy::scan_legacy;
pub use self::lexer::scan;
pub use self::token::Token;
