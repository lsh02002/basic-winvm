use super::{call, format_using, lookup, FUNCTIONS};
use crate::value::Value::{self, Boolean, Number, Text};

fn invoke(name: &str, args: &[Value]) -> Result<Value, String> {
    call(lookup(name).expect("registered function"), args)
}

fn string(s: &str) -> Value {
    Text(s.into())
}

#[test]
fn function_ids_are_stable() {
    let expected = [
        "LEN", "LEFT$", "RIGHT$", "MID$", "INSTR", "ASC", "CHR$", "STR$", "VAL", "HEX$", "OCT$",
        "SPACE$", "STRING$", "MKI$", "MKS$", "MKD$", "CVI", "CVS", "CVD", "DATE$", "TIME$",
        "ENVIRON$",
    ];

    assert_eq!(FUNCTIONS.len(), expected.len());

    for (id, name) in expected.iter().enumerate() {
        assert_eq!(lookup(name), Some(id));
        assert_eq!(FUNCTIONS[id].0, *name);
    }

    assert_eq!(lookup("UNKNOWN"), None);
}

#[test]
fn unicode_string_operations() {
    assert_eq!(invoke("LEN", &[string("가나다")]), Ok(Number(3.0)));
    assert_eq!(
        invoke("LEFT$", &[string("가나다"), Number(2.0)]),
        Ok(string("가나"))
    );
    assert_eq!(
        invoke("RIGHT$", &[string("가나다"), Number(2.0)]),
        Ok(string("나다"))
    );
    assert_eq!(
        invoke("MID$", &[string("가나다"), Number(2.0), Number(1.0)]),
        Ok(string("나"))
    );
    assert_eq!(
        invoke("INSTR", &[string("가나다"), string("나")]),
        Ok(Number(2.0))
    );
    assert_eq!(
        invoke("STRING$", &[Number(3.0), string("A")]),
        Ok(string("AAA"))
    );
}

#[test]
fn string_numeric_conversions() {
    assert_eq!(invoke("VAL", &[string(" -12.5D1tail")]), Ok(Number(-125.0)));
    assert_eq!(invoke("HEX$", &[Number(-1.0)]), Ok(string("FFFF")));
    assert_eq!(invoke("STR$", &[Number(12.0)]), Ok(string(" 12")));
    assert_eq!(invoke("ASC", &[string("A")]), Ok(Number(65.0)));
    assert_eq!(invoke("CHR$", &[Number(65.0)]), Ok(string("A")));
}

#[test]
fn binary_round_trips() {
    for (pack, unpack, value) in [
        ("MKI$", "CVI", -1234.0),
        ("MKS$", "CVS", -12.5),
        ("MKD$", "CVD", -12.5),
    ] {
        let packed = invoke(pack, &[Number(value)]).unwrap();
        assert_eq!(invoke(unpack, &[packed]), Ok(Number(value)));
    }
}

#[test]
fn print_using_and_argument_errors() {
    assert_eq!(
        format_using(
            "###.## ! &",
            &[Number(12.5), string("abc"), string("hello")]
        ),
        Ok(" 12.50 a hello".into())
    );
    assert_eq!(
        invoke("STRING$", &[Number(1.0), Boolean(true)]),
        Err("Type mismatch".into())
    );
    assert_eq!(
        invoke("ENVIRON$", &[string("INVALID=NAME")]),
        Ok(string(""))
    );
    assert_eq!(call(usize::MAX, &[]), Err("Invalid string function".into()));
    assert_eq!(invoke("LEN", &[]), Err("Wrong number of arguments".into()));
}
