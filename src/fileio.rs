use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter};
use std::path::PathBuf;

mod lifecycle;
mod input;
mod output;
mod status;
mod filesystem;

#[cfg(test)]
mod tests;

pub enum FileHandle {
    Input(BufReader<File>),

    Output {
        writer: BufWriter<File>,
        column: usize,
    },
}

struct FileEntry {
    path: PathBuf,
    handle: FileHandle,
}

#[derive(Default)]
pub struct FileTable {
    handles: BTreeMap<u8, FileEntry>,
}

fn io_error(error: io::Error) -> String {
    let message = match error.kind() {
        io::ErrorKind::NotFound => "File not found",
        io::ErrorKind::PermissionDenied => "Permission denied",
        io::ErrorKind::AlreadyExists => "File already exists",
        io::ErrorKind::InvalidInput => "Bad file name",

        _ => "Device I/O error",
    };

    format!("{message}: {error}")
}

pub fn file_number(n: f64) -> Result<u8, String> {
    if !n.is_finite() || n.fract() != 0.0 || !(1.0..=255.0).contains(&n) {
        return Err("Bad file number".into());
    }

    Ok(n as u8)
}
