use crate::value::Value;
use super::arguments::{integer, number, text};

pub(super) fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    use Value::{Number, Text};

    let result = match name {
        // 정수 바이너리 변환
        "MKI$" => {
            let n = integer(&args[0], -32768, 32767)? as i16;

            Text(bytes_to_text(&n.to_le_bytes()))
        }

        "CVI" => {
            let bytes = read_bytes::<2>(text(&args[0])?)?;

            Number(i16::from_le_bytes(bytes) as f64)
        }

        // MBF 실수 바이너리 변환
        "MKS$" => { Text(encode_mbf(number(&args[0])?, 4)?) }

        "MKD$" => { Text(encode_mbf(number(&args[0])?, 8)?) }

        "CVS" => { Number(decode_mbf(&read_bytes::<4>(text(&args[0])?)?)?) }

        "CVD" => { Number(decode_mbf(&read_bytes::<8>(text(&args[0])?)?)?) }

        _ => {
            return Err("Unknown string function".into());
        }
    };

    Ok(result)
}

fn bytes_to_text(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| char::from(b))
        .collect()
}

fn read_bytes<const N: usize>(s: &str) -> Result<[u8; N], String> {
    let mut result = [0u8; N];
    let mut chars = s.chars();

    for byte in &mut result {
        let c = chars.next().ok_or("Illegal function call")?;

        *byte = u8::try_from(c as u32).map_err(|_| "Invalid binary string")?;
    }

    Ok(result)
}

fn encode_mbf(n: f64, size: usize) -> Result<String, String> {
    if !n.is_finite() {
        return Err("Overflow".into());
    }

    if n == 0.0 {
        return Ok(bytes_to_text(&vec![0; size]));
    }

    let bits = n.abs().to_bits();

    let exponent = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1u64 << 52) - 1);

    let mut mbf_exp = exponent - 1023 + 129;

    if mbf_exp <= 0 {
        return Ok(bytes_to_text(&vec![0; size]));
    }

    let precision = if size == 4 { 23 } else { 55 };

    let mut mantissa = if size == 4 {
        // 52비트 -> 23비트, 반올림
        (fraction + (1u64 << 28)) >> 29
    } else {
        fraction << 3
    };

    if mantissa == (1u64 << precision) {
        mantissa = 0;
        mbf_exp += 1;
    }

    if mbf_exp > 255 {
        return Err("Overflow".into());
    }

    if n.is_sign_negative() {
        mantissa |= 1u64 << precision;
    }

    let mut bytes = mantissa.to_le_bytes();
    bytes[size - 1] = mbf_exp as u8;

    Ok(bytes_to_text(&bytes[..size]))
}

fn decode_mbf(bytes: &[u8]) -> Result<f64, String> {
    let size = bytes.len();

    if size != 4 && size != 8 {
        return Err("Invalid MBF size".into());
    }

    let exponent = bytes[size - 1];

    if exponent == 0 {
        return Ok(0.0);
    }

    let precision = if size == 4 { 23 } else { 55 };

    let mut raw = [0u8; 8];

    raw[..size - 1].copy_from_slice(&bytes[..size - 1]);

    let bits = u64::from_le_bytes(raw);

    let sign_bit = 1u64 << precision;

    let sign = if (bits & sign_bit) != 0 { -1.0 } else { 1.0 };

    let fraction = bits & (sign_bit - 1);

    let mantissa = 1.0 + (fraction as f64) / (sign_bit as f64);

    Ok(sign * mantissa * (2f64).powi((exponent as i32) - 129))
}
