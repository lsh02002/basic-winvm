use super::Token;

pub(super) fn scan_string(source: &str, mut i: usize) -> Result<(Token, usize), String> {
    let s = source.as_bytes();
    use Token::StringLit;
    let begin = i;

    while i < s.len() && s[i] != b'"' {
        i += 1;
    }

    if i == s.len() {
        return Err("unterminated string".into());
    }

    let value = source[begin..i].to_string();

    i += 1; // 닫는 큰따옴표 소비

    Ok((StringLit(value), i))
}
