use std::io::Write;

use super::{io_error, FileHandle, FileTable};

impl FileTable {
    pub fn write_text(&mut self, number: u8, text: &str) -> Result<(), String> {
        let entry = self.handles.get_mut(&number).ok_or("Bad file number")?;

        match &mut entry.handle {
            FileHandle::Output { writer, column } => {
                writer.write_all(text.as_bytes()).map_err(io_error)?;

                for ch in text.chars() {
                    match ch {
                        '\r' | '\n' => {
                            *column = 0;
                        }

                        '\t' => {
                            *column += 8 - (*column % 8);
                        }

                        _ => {
                            *column += 1;
                        }
                    }
                }

                Ok(())
            }

            _ => Err("Bad file mode".into()),
        }
    }

    pub fn column(&self, number: u8) -> Result<usize, String> {
        let entry = self.handles.get(&number).ok_or("Bad file number")?;

        match &entry.handle {
            FileHandle::Output { column, .. } => { Ok(*column) }

            _ => Err("Bad file mode".into()),
        }
    }

    pub fn print_zone(&mut self, number: u8) -> Result<(), String> {
        let column = self.column(number)?;

        let spaces = 14 - (column % 14);

        self.write_text(number, &" ".repeat(spaces))
    }

    pub fn newline(&mut self, number: u8) -> Result<(), String> {
        self.write_text(number, "\r\n")
    }
}
