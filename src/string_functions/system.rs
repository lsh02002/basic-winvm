use crate::value::Value;
use super::arguments::position;

pub(super) fn call(name: &str, args: &[Value]) -> Result<Value, String> {
    use Value::{ Number, Text };

    let result = match name {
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

                | Value::Boolean(_)
                | Value::Record { .. }
                | Value::Object { .. }
                | Value::Collection { .. }
                | Value::Closure(_)
                | Value::Task(_) => {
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
