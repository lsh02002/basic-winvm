use std::collections::BTreeMap;

use super::Editor;

fn rewrite_targets(source: &str, mapping: &BTreeMap<u32, u32>) -> Result<String, String> {
    let bytes = source.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            // 작은따옴표 주석 무시
            b'\'' => {
                break;
            }

            // 문자열 내부 무시
            b'"' => {
                i += 1;

                while i < bytes.len() && bytes[i] != b'"' {
                    i += 1;
                }

                if i < bytes.len() {
                    i += 1;
                }
            }

            // 키워드 및 식별자
            b'A'..=b'Z' | b'a'..=b'z' | b'_' => {
                let begin = i;

                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }

                if bytes.get(i) == Some(&b'$') {
                    i += 1;
                }

                let word = source[begin..i].to_ascii_uppercase();

                if word == "REM" {
                    break;
                }

                if matches!(
                    word.as_str(),
                    "GOTO" | "THEN" | "GOSUB" | "RESUME" | "RESTORE"
                ) {
                    use crate::scanner::{scan, Token};

                    let prefix = scan(&source[..begin])?;

                    let is_on = prefix.first() == Some(&Token::On);

                    let special_on =
                        is_on && matches!(prefix.get(1), Some(Token::Error | Token::Key));

                    let multiple =
                        is_on && !special_on && matches!(word.as_str(), "GOTO" | "GOSUB");

                    let mut replacements = Vec::new();

                    loop {
                        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                            i += 1;
                        }

                        let start = i;

                        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                            i += 1;
                        }

                        if start == i {
                            break;
                        }

                        let number = source[start..i]
                            .parse::<f64>()
                            .map_err(|_| "invalid jump target")?;

                        if number < 0.0 || number > (u32::MAX as f64) || number.fract() != 0.0 {
                            return Err("invalid jump target".into());
                        }

                        let old = number as u32;

                        // RESUME 0, ON ERROR GOTO 0,
                        // ON KEY(n) GOSUB 0은 변경하지 않음
                        if old != 0 || !(word == "RESUME" || special_on) {
                            let new = mapping
                                .get(&old)
                                .ok_or_else(|| format!("undefined line {old}"))?;

                            replacements.push((start..i, new.to_string()));
                        }

                        if !multiple {
                            break;
                        }

                        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                            i += 1;
                        }

                        if bytes.get(i) != Some(&b',') {
                            break;
                        }

                        i += 1;
                    }

                    let mut result = source.to_string();

                    // 뒤에서부터 변경해야 문자열 위치가 유지됨
                    for (range, value) in replacements.into_iter().rev() {
                        result.replace_range(range, &value);
                    }

                    return Ok(result);
                }
            }

            _ => {
                i += 1;
            }
        }
    }

    Ok(source.to_string())
}

impl Editor {
    pub fn renum(&mut self, new_start: u32, old_start: u32, step: u32) -> Result<(), String> {
        if step == 0 {
            return Err("RENUM step must not be zero".into());
        }

        let mut mapping = BTreeMap::new();
        let mut next = new_start as u64;
        let mut previous = None;

        // 기존 행 번호 -> 새로운 행 번호
        for &old in self.lines.keys() {
            let new = if old < old_start {
                old
            } else {
                if next > 65529 {
                    return Err("line number out of range".into());
                }

                let number = next as u32;
                next += step as u64;

                number
            };

            // 기존 프로그램 순서를 바꾸면 안 됨
            if previous.is_some_and(|prev| new <= prev) {
                return Err("RENUM changes line order".into());
            }

            mapping.insert(old, new);
            previous = Some(new);
        }

        let mut updated = BTreeMap::new();

        for (&old, source) in &self.lines {
            let new = mapping[&old];

            // GOTO, THEN 참조 번호도 수정
            let code = rewrite_targets(source, &mapping).map_err(|e| format!("line {old}: {e}"))?;

            updated.insert(new, code);
        }

        self.lines = updated;

        Ok(())
    }
}
