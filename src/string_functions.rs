use crate::value::Value;

// (함수 이름, 최소 인자 수, 최대 인자 수)
pub const FUNCTIONS: &[(&str, usize, usize)] = &[
    ("LEN", 1, 1),
    ("LEFT$", 2, 2),
    ("RIGHT$", 2, 2),
    ("MID$", 2, 3),
    ("INSTR", 2, 3),
    ("ASC", 1, 1),
    ("CHR$", 1, 1),
    ("STR$", 1, 1),
    ("VAL", 1, 1),
    ("HEX$", 1, 1),
    ("OCT$", 1, 1),
    ("SPACE$", 1, 1),
    ("STRING$", 2, 2),
    ("MKI$", 1, 1),
    ("MKS$", 1, 1),
    ("MKD$", 1, 1),
    ("CVI", 1, 1),
    ("CVS", 1, 1),
    ("CVD", 1, 1),
    ("DATE$", 0, 0),
    ("TIME$", 0, 0),
    ("ENVIRON$", 1, 1),
];

pub fn lookup(name: &str) -> Option<usize> {
    FUNCTIONS.iter().position(|f| f.0 == name)
}

fn number(v: &Value) -> Result<f64, String> {
    match v {
        Value::Number(n) => Ok(*n),
        _ => Err("Type mismatch".into()),
    }
}

fn text(v: &Value) -> Result<&str, String> {
    match v {
        Value::Text(s) => Ok(s),
        _ => Err("Type mismatch".into()),
    }
}

fn integer(v: &Value, min: i64, max: i64) -> Result<i64, String> {
    let n = number(v)?.round();

    if !n.is_finite() || n < (min as f64) || n > (max as f64) {
        return Err("Illegal function call".into());
    }

    Ok(n as i64)
}

fn length(v: &Value) -> Result<usize, String> {
    Ok(integer(v, 0, 255)? as usize)
}

fn position(v: &Value) -> Result<usize, String> {
    Ok(integer(v, 1, 255)? as usize)
}

pub fn call(id: usize, args: &[Value]) -> Result<Value, String> {
    let &(name, min, max) = FUNCTIONS.get(id).ok_or("Invalid string function")?;

    if args.len() < min || args.len() > max {
        return Err("Wrong number of arguments".into());
    }

    use Value::{ Number, Text };

    let result = match name {
        // 문자열 길이
        "LEN" => {
            let s = text(&args[0])?;

            Number(s.chars().count() as f64)
        }

        // 왼쪽 문자열 추출
        "LEFT$" => {
            let s = text(&args[0])?;
            let n = length(&args[1])?;

            Text(s.chars().take(n).collect())
        }

        // 오른쪽 문자열 추출
        "RIGHT$" => {
            let s = text(&args[0])?;
            let n = length(&args[1])?;

            let start = s.chars().count().saturating_sub(n);

            Text(s.chars().skip(start).collect())
        }

        // 중간 문자열 추출
        "MID$" => {
            let s = text(&args[0])?;
            let start = position(&args[1])? - 1;

            let count = if args.len() == 3 { length(&args[2])? } else { usize::MAX };

            Text(s.chars().skip(start).take(count).collect())
        }

        // 문자열 검색
        "INSTR" => {
            let (start, source, target) = if args.len() == 3 {
                (position(&args[0])? - 1, text(&args[1])?, text(&args[2])?)
            } else {
                (0, text(&args[0])?, text(&args[1])?)
            };

            let source: Vec<char> = source.chars().collect();

            let target: Vec<char> = target.chars().collect();

            let result = if start >= source.len() {
                0
            } else if target.is_empty() {
                start + 1
            } else {
                source[start..]
                    .windows(target.len())
                    .position(|w| w == target.as_slice())
                    .map(|p| p + start + 1)
                    .unwrap_or(0)
            };

            Number(result as f64)
        }

        // 문자 코드
        "ASC" => {
            let c = text(&args[0])?.chars().next().ok_or("Illegal function call")?;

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
        "VAL" => { Number(parse_val(text(&args[0])?)?) }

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

        // 공백 문자열
        "SPACE$" => {
            let n = length(&args[0])?;

            Text(" ".repeat(n))
        }

        // 문자 반복
        "STRING$" => {
            let count = length(&args[0])?;
            let c = match &args[1] {
                Number(_) => { char::from(length(&args[1])? as u8) }

                Text(s) => { s.chars().next().ok_or("Illegal function call")? }

                Value::Boolean(_) | Value::Record { .. } => {
                    return Err("Type mismatch".into());
                }
            };

            Text(c.to_string().repeat(count))
        }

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

        // 현재 날짜
        "DATE$" => { Text(chrono::Local::now().format("%m-%d-%Y").to_string()) }

        // 현재 시간
        "TIME$" => { Text(chrono::Local::now().format("%H:%M:%S").to_string()) }

        // 환경 변수
        "ENVIRON$" => {
            match &args[0] {
                Text(name) => {
                    if name.contains('=') || name.contains('\0') {
                        Text(String::new())
                    } else {
                        Text(std::env::var(name).unwrap_or_default())
                    }
                }

                Number(_) => {
                    let n = position(&args[0])?;

                    let value = std::env
                        ::vars_os()
                        .nth(n - 1)
                        .map(|(k, v)| {
                            format!("{}={}", k.to_string_lossy(), v.to_string_lossy())
                        })
                        .unwrap_or_default();

                    Text(value)
                }

                Value::Boolean(_) | Value::Record { .. } => {
                    return Err("Type mismatch".into());
                }
            }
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
        let digits: String = body
            .chars()
            .take_while(|c| c.is_digit(base))
            .collect();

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

pub fn format_using(pattern: &str, values: &[Value]) -> Result<String, String> {
    let chars: Vec<char> = pattern.chars().collect();

    let mut result = String::new();
    let mut index = 0;

    while index < values.len() {
        let before = index;
        let mut pos = 0;

        while pos < chars.len() {
            match chars[pos] {
                '#' => {
                    let start = pos;
                    let mut decimals = 0;

                    // 정수 부분
                    while chars.get(pos) == Some(&'#') {
                        pos += 1;
                    }

                    // 소수점 부분
                    if chars.get(pos) == Some(&'.') && chars.get(pos + 1) == Some(&'#') {
                        pos += 1;

                        while chars.get(pos) == Some(&'#') {
                            decimals += 1;
                            pos += 1;
                        }
                    }

                    let width = pos - start;

                    let Some(value) = values.get(index) else {
                        return Ok(result);
                    };

                    let Value::Number(n) = value else {
                        return Err("type mismatch".into());
                    };

                    if !n.is_finite() {
                        return Err("overflow".into());
                    }

                    let text = format!("{:.*}", decimals, n);

                    if text.len() > width {
                        result.push('%');
                        result.push_str(&text);
                    } else {
                        result.push_str(&" ".repeat(width - text.len()));

                        result.push_str(&text);
                    }

                    index += 1;
                }

                '!' | '&' => {
                    let Some(value) = values.get(index) else {
                        return Ok(result);
                    };

                    let Value::Text(s) = value else {
                        return Err("type mismatch".into());
                    };

                    if chars[pos] == '!' {
                        result.push(s.chars().next().unwrap_or(' '));
                    } else {
                        result.push_str(s);
                    }

                    index += 1;
                    pos += 1;
                }

                '_' => {
                    pos += 1;

                    let ch = chars.get(pos).copied().ok_or("illegal function call")?;

                    result.push(ch);

                    pos += 1;
                }

                ch => {
                    result.push(ch);
                    pos += 1;
                }
            }
        }

        // 출력 형식이 없으면 무한 반복 방지
        if index == before {
            return Err("illegal function call".into());
        }
    }

    Ok(result)
}
