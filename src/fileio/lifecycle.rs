use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use super::{io_error, FileEntry, FileHandle, FileTable};

impl FileTable {
    pub(super) fn ensure_closed(&self, path: &Path) -> Result<(), String> {
        if let Ok(canonical) = path.canonicalize() {
            if self.handles.values().any(|entry| entry.path == canonical) {
                return Err("File already open".into());
            }
        }

        Ok(())
    }

    pub fn open(&mut self, path: &str, number: u8, mode: usize) -> Result<(), String> {
        if self.handles.contains_key(&number) {
            return Err("File already open".into());
        }

        if path.is_empty() || path.contains('\0') {
            return Err("Bad file name".into());
        }

        let path = Path::new(path);

        self.ensure_closed(path)?;

        let handle = match mode {
            // INPUT
            0 => {
                let file = File::open(path).map_err(io_error)?;

                FileHandle::Input(BufReader::new(file))
            }

            // OUTPUT
            1 => {
                let file = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(path)
                    .map_err(io_error)?;

                FileHandle::Output {
                    writer: BufWriter::new(file),
                    column: 0,
                }
            }

            // APPEND
            2 => {
                let file = OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(path)
                    .map_err(io_error)?;

                FileHandle::Output {
                    writer: BufWriter::new(file),
                    column: 0,
                }
            }

            _ => {
                return Err("Bad file mode".into());
            }
        };

        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());

        self.handles.insert(number, FileEntry {
            path,
            handle,
        });

        Ok(())
    }

    pub fn close(&mut self, number: u8) -> Result<(), String> {
        let entry = self.handles.get_mut(&number).ok_or("Bad file number")?;

        if let FileHandle::Output { writer, .. } = &mut entry.handle {
            writer.flush().map_err(io_error)?;
        }

        self.handles.remove(&number);

        Ok(())
    }

    pub fn close_all(&mut self) -> Result<(), String> {
        for entry in self.handles.values_mut() {
            if let FileHandle::Output { writer, .. } = &mut entry.handle {
                writer.flush().map_err(io_error)?;
            }
        }

        self.handles.clear();

        Ok(())
    }
}
