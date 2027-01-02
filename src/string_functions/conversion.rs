use super::arguments::{integer, length, number, text};
use crate::value::Value;

pub(super) fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    use Value::{Number, Text};

    let result = match name {
        // 문자 코드
        "ASC" => {
            let c = text(&args[0])?
                .chars()
                .next()
                .ok_or("Illegal function call")?;

            if (c as u32) > 255 {
                return Err("Illegal character code".into());
            }

            Number(c as u32 as f64)
        }

        // 문자 코드 -> 문자
        "CHR$" => {
            let n = length(&args[0])?;

            Text(char::from(n as u8).to_string())
        }

        // 숫자 -> 문자열
        "STR$" => {
            let n = number(&args[0])?;

            if !n.is_finite() {
                return Err("Overflow".into());
            }

            if n == 0.0 {
                Text(" 0".into())
            } else if n > 0.0 {
                Text(format!(" {n}"))
            } else {
                Text(n.to_string())
            }
        }

        // 문자열 -> 숫자
        "VAL" => Number(parse_val(text(&args[0])?)?),

        // 16진수 문자열
        "HEX$" => {
            let n = integer(&args[0], -32768, 65535)? as u16;

            Text(format!("{n:X}"))
        }

        // 8진수 문자열
        "OCT$" => {
            let n = integer(&args[0], -32768, 65535)? as u16;

            Text(format!("{n:o}"))
        }

        _ => {
            return Err("Unknown string function".into());
        }
    };

    Ok(result)
}

fn parse_val(s: &str) -> Result<f64, String> {
    let s = s.trim_start().to_ascii_uppercase();

    let (sign, body) = if let Some(s) = s.strip_prefix('-') {
        (-1.0, s)
    } else if let Some(s) = s.strip_prefix('+') {
        (1.0, s)
    } else {
        (1.0, s.as_str())
    };

    // 16진수 및 8진수
    let radix = if let Some(v) = body.strip_prefix("&H") {
        Some((16, v))
    } else if let Some(v) = body.strip_prefix("&O") {
        Some((8, v))
    } else {
        body.strip_prefix('&').map(|v| (8, v))
    };

    if let Some((base, body)) = radix {
        let digits: String = body.chars().take_while(|c| c.is_digit(base)).collect();

        if digits.is_empty() {
            return Ok(0.0);
        }

        let value = u16::from_str_radix(&digits, base).map_err(|_| "Overflow")?;

        return Ok(sign * (value as i16 as f64));
    }

    let bytes = body.as_bytes();
    let mut i = 0;

    // 정수부
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }

    // 소수부
    if bytes.get(i) == Some(&b'.') {
        i += 1;

        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }

    // 지수부
    if matches!(bytes.get(i), Some(b'E' | b'D')) {
        let exponent_start = i;

        i += 1;

        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }

        let digits_start = i;

        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }

        if i == digits_start {
            i = exponent_start;
        }
    }

    let parsed = body[..i].replace('D', "E");

    let n = parsed.parse::<f64>().unwrap_or(0.0);

    if !n.is_finite() {
        return Err("Overflow".into());
    }

    Ok(sign * n)
}
