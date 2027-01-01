use std::io::{BufRead, Seek, Write};

use super::{io_error, FileHandle, FileTable};

impl FileTable {
    pub fn eof(&mut self, number: u8) -> Result<bool, String> {
        let reader = self.reader(number)?;

        Ok(reader.fill_buf().map_err(io_error)?.is_empty())
    }

    pub fn lof(&mut self, number: u8) -> Result<u64, String> {
        let entry = self.handles.get_mut(&number).ok_or("Bad file number")?;

        match &mut entry.handle {
            FileHandle::Input(reader) => {
                Ok(reader.get_ref().metadata().map_err(io_error)?.len())
            }

            FileHandle::Output { writer, .. } => {
                writer.flush().map_err(io_error)?;

                Ok(writer.get_ref().metadata().map_err(io_error)?.len())
            }
        }
    }

    pub fn loc(&mut self, number: u8) -> Result<u64, String> {
        let entry = self.handles.get_mut(&number).ok_or("Bad file number")?;

        let position = match &mut entry.handle {
            FileHandle::Input(reader) => { reader.stream_position().map_err(io_error)? }

            FileHandle::Output { writer, .. } => {
                writer.flush().map_err(io_error)?;

                writer.get_ref().metadata().map_err(io_error)?.len()
            }
        };

        Ok(position / 128)
    }
}
