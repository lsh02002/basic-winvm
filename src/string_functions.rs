use crate::value::Value;

mod arguments;
mod binary;
mod conversion;
mod formatting;
mod system;
mod text_ops;

#[cfg(test)]
mod tests;

pub use formatting::format_using;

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

pub fn call(id: usize, args: &[Value]) -> Result<Value, String> {
    let &(name, min, max) = FUNCTIONS.get(id).ok_or("Invalid string function")?;

    if args.len() < min || args.len() > max {
        return Err("Wrong number of arguments".into());
    }

    match name {
        "LEN" | "LEFT$" | "RIGHT$" | "MID$" | "INSTR" | "SPACE$" | "STRING$" => {
            text_ops::call(name, args)
        }
        "ASC" | "CHR$" | "STR$" | "VAL" | "HEX$" | "OCT$" => conversion::call(name, args),
        "MKI$" | "CVI" | "MKS$" | "MKD$" | "CVS" | "CVD" => binary::call(name, args),
        "DATE$" | "TIME$" | "ENVIRON$" => system::call(name, args),
        _ => Err("Unknown string function".into()),
    }
}
