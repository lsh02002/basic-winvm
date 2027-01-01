use super::Token;

pub(super) fn scan_word(source: &str, start: usize, mut i: usize) -> (Option<Token>, usize) {
    let s = source.as_bytes();
    while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'_') {
        i += 1;
    }
    if matches!(s.get(i), Some(b'$' | b'%' | b'!' | b'#')) {
        i += 1;
    }
    let word = source[start..i].to_ascii_uppercase();
    (keyword_or_ident(word), i)
}

fn keyword_or_ident(word: String) -> Option<Token> {
    use Token::*;

    let token = match word.as_str() {
        "REM" => {
            return None;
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
        "CLASS" => Class,
        "NEW" => New,
        "PROPERTY" => Property,
        "SET" => Set,
        "EVENT" => Event,
        "ADDHANDLER" => AddHandler,
        "REMOVEHANDLER" => RemoveHandler,
        "RAISEEVENT" => RaiseEvent,
        "ADDRESSOF" => AddressOf,
        _ => Ident(word),
    };

    Some(token)
}
