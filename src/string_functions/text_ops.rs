use super::arguments::{length, position, text};
use crate::value::Value;

pub(super) fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    use Value::{Number, Text};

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

            let count = if args.len() == 3 {
                length(&args[2])?
            } else {
                usize::MAX
            };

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

        // 공백 문자열
        "SPACE$" => {
            let n = length(&args[0])?;

            Text(" ".repeat(n))
        }

        // 문자 반복
        "STRING$" => {
            let count = length(&args[0])?;
            let c = match &args[1] {
                Number(_) => char::from(length(&args[1])? as u8),
                Text(s) => s.chars().next().ok_or("Illegal function call")?,

                Value::Boolean(_)
                | Value::Record { .. }
                | Value::Object { .. }
                | Value::Collection { .. }
                | Value::Closure(_)
                | Value::Task(_) => {
                    return Err("Type mismatch".into());
                }
            };

            Text(c.to_string().repeat(count))
        }

        _ => {
            return Err("Unknown string function".into());
        }
    };

    Ok(result)
}
