use std::fs::File;
use std::io::{BufRead, BufReader};

use super::{io_error, FileHandle, FileTable};

fn peek_byte(reader: &mut BufReader<File>) -> Result<Option<u8>, String> {
    Ok(reader.fill_buf().map_err(io_error)?.first().copied())
}

fn take_byte(reader: &mut BufReader<File>) -> Result<Option<u8>, String> {
    let byte = peek_byte(reader)?;

    if byte.is_some() {
        reader.consume(1);
    }

    Ok(byte)
}

fn consume_separator(reader: &mut BufReader<File>) -> Result<(), String> {
    match peek_byte(reader)? {
        Some(b'\r') => {
            reader.consume(1);

            if peek_byte(reader)? == Some(b'\n') {
                reader.consume(1);
            }
        }

        Some(b',' | b'\n') => {
            reader.consume(1);
        }

        _ => {}
    }

    Ok(())
}

impl FileTable {
    pub(super) fn reader(&mut self, number: u8) -> Result<&mut BufReader<File>, String> {
        let entry = self.handles.get_mut(&number).ok_or("Bad file number")?;

        match &mut entry.handle {
            FileHandle::Input(reader) => Ok(reader),

            _ => Err("Bad file mode".into()),
        }
    }

    pub fn read_line(&mut self, number: u8) -> Result<String, String> {
        let reader = self.reader(number)?;

        let mut bytes = Vec::new();

        let count = reader.read_until(b'\n', &mut bytes).map_err(io_error)?;

        if count == 0 {
            return Err("Input past end".into());
        }

        if bytes.last() == Some(&b'\n') {
            bytes.pop();
        }

        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }

        String::from_utf8(bytes).map_err(|_| "Invalid file text encoding".into())
    }

    pub fn read_field(&mut self, number: u8) -> Result<String, String> {
        let reader = self.reader(number)?;

        // 앞쪽 공백과 빈 줄 건너뛰기
        while matches!(peek_byte(reader)?, Some(b' ' | b'\t' | b'\r' | b'\n')) {
            reader.consume(1);
        }

        let first = peek_byte(reader)?.ok_or("Input past end")?;
        let mut bytes = Vec::new();

        if first == b'"' {
            // 따옴표로 둘러싸인 문자열
            reader.consume(1);

            loop {
                match take_byte(reader)? {
                    Some(b'"') => {
                        if peek_byte(reader)? == Some(b'"') {
                            reader.consume(1);

                            bytes.push(b'"');
                        } else {
                            break;
                        }
                    }

                    Some(byte) => bytes.push(byte),

                    None => {
                        return Err("unterminated file string".into());
                    }
                }
            }

            while matches!(peek_byte(reader)?, Some(b' ' | b'\t')) {
                reader.consume(1);
            }

            if !matches!(peek_byte(reader)?, None | Some(b',' | b'\r' | b'\n')) {
                return Err("invalid file record separator".into());
            }

            consume_separator(reader)?;

            String::from_utf8(bytes).map_err(|_| { "Invalid file text encoding".into() })
        } else {
            // 일반 숫자 또는 문자열 읽기
            while let Some(byte) = peek_byte(reader)? {
                if matches!(byte, b',' | b'\r' | b'\n') {
                    break;
                }

                bytes.push(byte);

                reader.consume(1);
            }

            consume_separator(reader)?;

            let text = String::from_utf8(bytes).map_err(|_| "Invalid file text encoding")?;

            Ok(text.trim_end().to_string())
        }
    }
}
