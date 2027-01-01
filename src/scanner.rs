#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Number(f64),
    Ident(String),
    StringLit(String),
    Let,
    Print,
    If,
    Then,
    Goto,
    End,
    Plus,
    Minus,
    Star,
    Slash,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LParen,
    RParen,
    Eof,
    Comma,
    Semicolon,
    Tab,
    Spc,
    Locate,
    For,
    To,
    Step,
    Next,
    Input,
    While,
    Wend,
    List,
    Stop,
    Cls,
    Color,
    Tron,
    Troff,
    Swap,
    InkeyString,
    InputDollar,
    Read,
    Data,
    Dim,
    On,
    Error,
    Resume,
    Gosub,
    Return,
    Key,
    Off,
    Randomize,
    Colon,
    Else,
    And,
    Or,
    Xor,
    Mod,
    Not,
    Eqv,
    Imp,
    Caret,
    Backslash,
    Restore,
    DefInt,
    DefSng,
    DefDbl,
    DefStr,
    Option,
    Base,
    Def,
    Screen,
    Pset,
    Preset,
    Point,
    Line,
    Circle,
    Paint,
    Pcopy,
    Get,
    Put,
    Width,
    Palette,
    Window,
    View,
    Draw,
    Hash,
    Open,
    Close,
    Output,
    Append,
    As,
    Write,
    Kill,
    Name,
    Files,
    Poke,
    Seg,
    Beep,
    System,
    Using,
    Play,
    Sound,
    Sub,
    Function,
    Call,
    Block,
    Const,
    True,
    False,
    Type,
    Struct,
    Dot,
    Module,
    Import,
}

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
                let radix = match s.get(i) {
                    Some(b'H' | b'h') => {
                        i += 1;
                        16
                    }

                    Some(b'O' | b'o') => {
                        i += 1;
                        8
                    }

                    // &77 형식도 8진수로 처리
                    _ => 8,
                };

                let begin = i;

                while i < s.len() && (s[i] as char).is_digit(radix) {
                    i += 1;
                }

                if begin == i {
                    return Err(format!("expected numeric literal at column {}", start + 1));
                }

                let value = u16
                    ::from_str_radix(&source[begin..i], radix)
                    .map_err(|_| "numeric literal overflow")?;

                // 16비트 부호 있는 정수로 변환
                Number(value as i16 as f64)
            }
            b'.' if !s.get(i).is_some_and(|b| b.is_ascii_digit()) => Dot,
            b'0'..=b'9' | b'.' => {
                // 정수 부분
                while i < s.len() && s[i].is_ascii_digit() {
                    i += 1;
                }

                // 소수점 부분
                if c != b'.' && s.get(i) == Some(&b'.') {
                    i += 1;

                    while i < s.len() && s[i].is_ascii_digit() {
                        i += 1;
                    }
                }

                // 지수 표기법 E / D
                if matches!(s.get(i), Some(b'E' | b'e' | b'D' | b'd')) {
                    i += 1;

                    // 지수 부호
                    if matches!(s.get(i), Some(b'+' | b'-')) {
                        i += 1;
                    }

                    let exponent_start = i;

                    // 지수 숫자
                    while i < s.len() && s[i].is_ascii_digit() {
                        i += 1;
                    }

                    if i == exponent_start {
                        return Err("invalid numeric exponent".into());
                    }
                }

                // GW-BASIC D 지수를 Rust E 지수로 변환
                let literal = source[start..i].replace('D', "E").replace('d', "e");

                let value = literal
                    .parse::<f64>()
                    .map_err(|_| { format!("invalid number at column {}", start + 1) })?;

                if !value.is_finite() {
                    return Err("number out of range".into());
                }

                Number(value)
            }
            b'A'..=b'Z' | b'a'..=b'z' | b'_' => {
                while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'_') {
                    i += 1;
                }
                if matches!(s.get(i), Some(b'$' | b'%' | b'!' | b'#')) {
                    i += 1;
                }
                let word = source[start..i].to_ascii_uppercase();
                match word.as_str() {
                    "REM" => {
                        break;
                    }
                    "LET" => Let,
                    "PRINT" => Print,
                    "IF" => If,
                    "THEN" => Then,
                    "FOR" => For,
                    "TO" => To,
                    "STEP" => Step,
                    "NEXT" => Next,
                    "INPUT" => Input,
                    "WHILE" => While,
                    "WEND" => Wend,
                    "LIST" => List,
                    "STOP" => Stop,
                    "TAB" => Tab,
                    "SPC" => Spc,
                    "LOCATE" => Locate,
                    "CLS" => Cls,
                    "COLOR" => Color,
                    "TRON" => Tron,
                    "TROFF" => Troff,
                    "SWAP" => Swap,
                    "INKEY$" => InkeyString,
                    "INPUT$" => InputDollar,
                    "READ" => Read,
                    "DATA" => Data,
                    "DIM" => Dim,
                    "ON" => On,
                    "ERROR" => Error,
                    "RESUME" => Resume,
                    "GOSUB" => Gosub,
                    "RETURN" => Return,
                    "KEY" => Key,
                    "OFF" => Off,
                    "RANDOMIZE" => Randomize,
                    "GOTO" => Goto,
                    "END" => End,
                    "ELSE" => Else,
                    "AND" => And,
                    "OR" => Or,
                    "XOR" => Xor,
                    "MOD" => Mod,
                    "NOT" => Not,
                    "EQV" => Eqv,
                    "IMP" => Imp,
                    "RESTORE" => Restore,
                    "DEFINT" => DefInt,
                    "DEFSNG" => DefSng,
                    "DEFDBL" => DefDbl,
                    "DEFSTR" => DefStr,
                    "OPTION" => Option,
                    "BASE" => Base,
                    "DEF" => Def,
                    "SCREEN" => Screen,
                    "PSET" => Pset,
                    "PRESET" => Preset,
                    "POINT" => Point,
                    "LINE" => Line,
                    "CIRCLE" => Circle,
                    "PAINT" => Paint,
                    "PCOPY" => Pcopy,
                    "GET" => Get,
                    "PUT" => Put,
                    "WIDTH" => Width,
                    "PALETTE" => Palette,
                    "WINDOW" => Window,
                    "VIEW" => View,
                    "DRAW" => Draw,
                    "OPEN" => Open,
                    "CLOSE" => Close,
                    "OUTPUT" => Output,
                    "APPEND" => Append,
                    "AS" => As,
                    "WRITE" => Write,
                    "KILL" => Kill,
                    "NAME" => Name,
                    "FILES" => Files,
                    "POKE" => Poke,
                    "SEG" => Seg,
                    "BEEP" => Beep,
                    "SYSTEM" => System,
                    "USING" => Using,
                    "PLAY" => Play,
                    "SOUND" => Sound,
                    "SUB" => Sub,
                    "FUNCTION" => Function,
                    "CALL" => Call,
                    "BLOCK" => Block,
                    "CONST" => Const,
                    "TRUE" => True,
                    "FALSE" => False,
                    "TYPE" => Type,
                    "STRUCT" => Struct,
                    "MODULE" => Module,
                    "IMPORT" => Import,
                    _ => Ident(word),
                }
            }
            b'"' => {
                let begin = i;

                while i < s.len() && s[i] != b'"' {
                    i += 1;
                }

                if i == s.len() {
                    return Err("unterminated string".into());
                }

                let value = source[begin..i].to_string();

                i += 1; // 닫는 큰따옴표 소비

                StringLit(value)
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

pub fn scan_legacy(source: &str) -> Result<Vec<Token>, String> {
    let mut tokens = scan(source)?;

    for token in &mut tokens {
        let name = match token {
            Token::Sub => "SUB",
            Token::Function => "FUNCTION",
            Token::Call => "CALL",
            Token::Block => "BLOCK",
            Token::Const => "CONST",
            Token::True => "TRUE",
            Token::False => "FALSE",
            Token::Type => "TYPE",
            Token::Struct => "STRUCT",
            Token::Module => "MODULE",
            Token::Import => "IMPORT",
            _ => {
                continue;
            }
        };

        *token = Token::Ident(name.to_string());
    }

    Ok(tokens)
}
