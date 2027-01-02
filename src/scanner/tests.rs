use super::{scan, scan_legacy, Token};
use Token::*;

#[test]
fn modern_keywords_and_identifiers() {
    assert_eq!(
        scan("Module Math: Import \"math.bas\""),
        Ok(vec![
            Module,
            Ident("MATH".into()),
            Colon,
            Import,
            StringLit("math.bas".into()),
            Eof
        ])
    );

    assert_eq!(
        scan("sub function call block const true false type struct module import"),
        Ok(vec![
            Sub, Function, Call, Block, Const, True, False, Type, Struct, Module, Import, Eof
        ])
    );

    assert_eq!(
        scan("total_2% Name$ speed! amount# input$ inkey$"),
        Ok(vec![
            Ident("TOTAL_2%".into()),
            Ident("NAME$".into()),
            Ident("SPEED!".into()),
            Ident("AMOUNT#".into()),
            InputDollar,
            InkeyString,
            Eof,
        ])
    );
}

#[test]
fn legacy_preserves_new_keywords_as_identifiers() {
    let mut expected: Vec<Token> = [
        "SUB", "FUNCTION", "CALL", "BLOCK", "CONST", "TRUE", "FALSE", "TYPE", "STRUCT", "MODULE",
        "IMPORT",
    ]
    .iter()
    .map(|word| Ident((*word).into()))
    .collect();
    expected.extend(vec![Print, Let, Eof]);

    assert_eq!(
        scan_legacy("sub function call block const true false type struct module import print let"),
        Ok(expected)
    );
}

#[test]
fn operators_and_punctuation() {
    assert_eq!(
        scan("+ - * / ( ) = ^ \\ < <= <> > >= , ; : # ."),
        Ok(vec![
            Plus, Minus, Star, Slash, LParen, RParen, Eq, Caret, Backslash, Lt, Le, Ne, Gt, Ge,
            Comma, Semicolon, Colon, Hash, Dot, Eof,
        ])
    );
}

#[test]
fn decimal_literals_and_member_access() {
    assert_eq!(
        scan(".5 12.25 1.25D2 1e-2 12. -3 item.value"),
        Ok(vec![
            Number(0.5),
            Number(12.25),
            Number(125.0),
            Number(0.01),
            Number(12.0),
            Minus,
            Number(3.0),
            Ident("ITEM".into()),
            Dot,
            Ident("VALUE".into()),
            Eof,
        ])
    );
}

#[test]
fn radix_literals_keep_signed_sixteen_bit_semantics() {
    assert_eq!(
        scan("&HFFFF &O177777 &77 &h8000 &o10"),
        Ok(vec![
            Number(-1.0),
            Number(-1.0),
            Number(63.0),
            Number(-32768.0),
            Number(8.0),
            Eof
        ])
    );
}

#[test]
fn utf8_strings_and_closing_quote() {
    assert_eq!(
        scan("PRINT \"한글\"; \"\";42"),
        Ok(vec![
            Print,
            StringLit("한글".into()),
            Semicolon,
            StringLit("".into()),
            Semicolon,
            Number(42.0),
            Eof
        ])
    );
}

#[test]
fn comments_stop_the_current_line_and_keep_eof() {
    assert_eq!(
        scan("10 print 1 ' ignored @"),
        Ok(vec![Number(10.0), Print, Number(1.0), Eof])
    );
    assert_eq!(
        scan("print 2 rem ignored @"),
        Ok(vec![Print, Number(2.0), Eof])
    );
    assert_eq!(scan("rem @"), Ok(vec![Eof]));
    assert_eq!(scan("remark"), Ok(vec![Ident("REMARK".into()), Eof]));
    assert_eq!(scan("\t \r"), Ok(vec![Eof]));
}

#[test]
fn existing_error_messages_and_columns() {
    for (source, expected) in [
        ("&", "expected numeric literal at column 1"),
        ("&H10000", "numeric literal overflow"),
        ("1E+", "invalid numeric exponent"),
        ("1e999", "number out of range"),
        ("\"unterminated", "unterminated string"),
        ("foo?", "unexpected character at column 4"),
        ("a\n", "unexpected character at column 2"),
    ] {
        assert_eq!(scan(source), Err(expected.into()), "{source:?}");
        assert_eq!(scan_legacy(source), Err(expected.into()), "{source:?}");
    }
}
