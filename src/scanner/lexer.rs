use super::numbers::{scan_decimal, scan_radix};
use super::strings::scan_string;
use super::words::scan_word;
use super::Token;

pub fn scan(source: &str) -> Result<Vec<Token>, String> {
    use Token::*;
    let mut tokens = Vec::new();
    let s = source.as_bytes();
    let mut i = 0;
    while i < s.len() {
        let start = i;
        let c = s[i];
        i += 1;
        let token = match c {
            b' ' | b'\t' | b'\r' => {
                continue;
            }
            b'\'' => {
                break;
            }
            b'+' => Plus,
            b'-' => Minus,
            b'*' => Star,
            b'/' => Slash,
            b'(' => LParen,
            b')' => RParen,
            b'=' => Eq,
            b'^' => Caret,
            b'\\' => Backslash,
            b'<' =>
                match s.get(i) {
                    Some(b'=') => {
                        i += 1;
                        Le
                    }
                    Some(b'>') => {
                        i += 1;
                        Ne
                    }
                    _ => Lt,
                }
            b'>' => if s.get(i) == Some(&b'=') {
                i += 1;
                Ge
            } else {
                Gt
            }
            b',' => Comma,
            b';' => Semicolon,
            b':' => Colon,
            b'#' => Hash,
            b'&' => {
                let (token, next) = scan_radix(source, start, i)?;
                i = next;
                token
            }
            b'.' if !s.get(i).is_some_and(|b| b.is_ascii_digit()) => Dot,
            b'0'..=b'9' | b'.' => {
                let (token, next) = scan_decimal(source, start, i, c)?;
                i = next;
                token
            }
            b'A'..=b'Z' | b'a'..=b'z' | b'_' => {
                let (token, next) = scan_word(source, start, i);
                i = next;
                match token {
                    Some(token) => token,
                    None => break,
                }
            }
            b'"' => {
                let (token, next) = scan_string(source, i)?;
                i = next;
                token
            }
            _ => {
                return Err(format!("unexpected character at column {}", start + 1));
            }
        };
        tokens.push(token);
    }
    tokens.push(Eof);
    Ok(tokens)
}
