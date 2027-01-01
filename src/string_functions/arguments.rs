// Shared argument validation.
use crate::value::Value;

pub(super) fn number(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => Ok(*n),
        _ => Err("Type mismatch".into()),
    }
}

pub(super) fn text(v: &Value) -> Result<&str, String> {
    match v {
        Value::Text(s) => Ok(s),
        _ => Err("Type mismatch".into()),
    }
}

pub(super) fn integer(v: &Value, min: i64, max: i64) -> Result<i64, String> {
    let n = number(v)?.round();

    if !n.is_finite() || n < (min as f64) || n > (max as f64) {
        return Err("Illegal function call".into());
    }

    Ok(n as i64)
}

pub(super) fn length(v: &Value) -> Result<usize, String> {
    Ok(integer(v, 0, 255)? as usize)
}

pub(super) fn position(v: &Value) -> Result<usize, String> {
    Ok(integer(v, 1, 255)? as usize)
}
