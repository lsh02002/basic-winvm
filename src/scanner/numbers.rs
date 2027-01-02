use super::Token;

pub(super) fn scan_radix(
    source: &str,
    start: usize,
    mut i: usize,
) -> Result<(Token, usize), String> {
    let s = source.as_bytes();
    use Token::Number;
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

    let value =
        u16::from_str_radix(&source[begin..i], radix).map_err(|_| "numeric literal overflow")?;

    // 16비트 부호 있는 정수로 변환
    Ok((Number(value as i16 as f64), i))
}

pub(super) fn scan_decimal(
    source: &str,
    start: usize,
    mut i: usize,
    c: u8,
) -> Result<(Token, usize), String> {
    let s = source.as_bytes();
    use Token::Number;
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
        .map_err(|_| format!("invalid number at column {}", start + 1))?;

    if !value.is_finite() {
        return Err("number out of range".into());
    }

    Ok((Number(value), i))
}
