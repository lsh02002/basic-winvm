// (함수 이름, 최소 인자 수, 최대 인자 수)
pub const FUNCTIONS: &[(&str, usize, usize)] = &[
    ("ABS", 1, 1),
    ("SGN", 1, 1),
    ("INT", 1, 1),
    ("FIX", 1, 1),
    ("SQR", 1, 1),
    ("SIN", 1, 1),
    ("COS", 1, 1),
    ("TAN", 1, 1),
    ("ATN", 1, 1),
    ("EXP", 1, 1),
    ("LOG", 1, 1),
    ("CINT", 1, 1),
    ("CSNG", 1, 1),
    ("CDBL", 1, 1),
    ("RND", 0, 1),
    ("TIMER", 0, 0),
    ("POS", 1, 1),
    ("CSRLIN", 0, 0),
    ("ERR", 0, 0),
    ("ERL", 0, 0),
    ("FRE", 1, 1),
    ("EOF", 1, 1),
    ("LOF", 1, 1),
    ("LOC", 1, 1),
    ("PEEK", 1, 1),
];

pub fn lookup(name: &str) -> Option<usize> {
    FUNCTIONS.iter().position(|f| f.0 == name)
}

pub fn math(name: &str, x: f64) -> Result<f64, String> {
    if !x.is_finite() {
        return Err("Overflow".into());
    }

    let result = match name {
        "ABS" => x.abs(),

        "SGN" => {
            if x > 0.0 {
                1.0
            } else if x < 0.0 {
                -1.0
            } else {
                0.0
            }
        }

        "INT" => x.floor(),

        "FIX" => x.trunc(),

        "SQR" => {
            if x < 0.0 {
                return Err("Illegal function call".into());
            }

            x.sqrt()
        }

        "SIN" => x.sin(),

        "COS" => x.cos(),

        "TAN" => x.tan(),

        "ATN" => x.atan(),

        "EXP" => x.exp(),

        "LOG" => {
            if x <= 0.0 {
                return Err("Illegal function call".into());
            }

            x.ln()
        }

        "CINT" => {
            let n = x.round();

            if !(-32768.0..=32767.0).contains(&n) {
                return Err("Overflow".into());
            }

            n
        }

        "CSNG" => {
            // f64 -> f32 -> f64
            x as f32 as f64
        }

        // 기존 VM에서 이미 f64를 사용함
        "CDBL" => x,

        _ => {
            return Err(format!("Unknown math function {name}"));
        }
    };

    if !result.is_finite() {
        return Err("Overflow".into());
    }

    Ok(result)
}

pub fn error_code(message: &str) -> u32 {
    let msg = message.to_ascii_lowercase();

    // ERROR 문으로 발생시킨 사용자 정의 오류
    if let Some(code) = msg.strip_prefix("basic error ") {
        return code.parse::<u32>().unwrap_or(255);
    }
    if msg.contains("bad file number") {
        return 52;
    }
    if msg.contains("file not found") {
        return 53;
    }
    if msg.contains("bad file mode") {
        return 54;
    }
    if msg.contains("file already open") {
        return 55;
    }
    if msg.contains("device i/o error") {
        return 57;
    }
    if msg.contains("file already exists") {
        return 58;
    }
    if msg.contains("input past end") {
        return 62;
    }
    if msg.contains("bad file name") {
        return 64;
    }
    if msg.contains("permission denied") {
        return 70;
    }

    if msg.contains("return without gosub") {
        3
    } else if msg.contains("out of data") {
        4
    } else if msg.contains("illegal function")
        || msg.contains("illegal key")
        || msg.contains("illegal screen")
        || msg.contains("illegal color")
        || msg.contains("sprite array too small")
        || msg.contains("invalid sprite")
    {
        5
    } else if msg.contains("overflow") {
        6
    } else if msg.contains("out of memory") {
        7
    } else if msg.contains("undefined target") {
        8
    } else if msg.contains("subscript") || msg.contains("array not dimensioned") {
        9
    } else if msg.contains("duplicate dim") {
        10
    } else if msg.contains("division by zero") {
        11
    } else if msg.contains("type mismatch")
        || msg.contains("expected number")
        || msg.contains("invalid string operation")
    {
        13
    } else if msg.contains("string too long") {
        15
    } else if msg.contains("resume without error") {
        20
    } else if msg.contains("undefined user function") {
        18
    } else {
        // 아직 매핑되지 않은 VM 오류
        255
    }
}
