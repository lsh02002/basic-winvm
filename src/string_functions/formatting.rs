// PRINT USING formatting.
use crate::value::Value;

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
