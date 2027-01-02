use super::native::GuiRuntime;

use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
};

use windows_sys::Win32::UI::Controls::Dialogs::*;

impl GuiRuntime {
    pub(crate) fn file_dialog(
        &mut self,
        title: &str,
        pattern: &str,
        save: bool,
    ) -> Result<String, String> {
        if title.contains('\0') || pattern.contains('\0') || pattern.trim().is_empty() {
            return Err("Invalid file dialog parameters".into());
        }

        let title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let filter = format!("Files ({pattern})\0{pattern}\0All files\0*.*\0\0");
        let filter: Vec<u16> = filter.encode_utf16().collect();

        let mut buffer = vec![0u16; 32768];

        let owner = if self.is_open() {
            self.hwnd.unwrap_or(null_mut())
        } else {
            null_mut()
        };
        let mut dialog: OPENFILENAMEW = unsafe { zeroed() };

        dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        dialog.hwndOwner = owner;
        dialog.lpstrTitle = title.as_ptr();
        dialog.lpstrFilter = filter.as_ptr();
        dialog.nFilterIndex = 1;
        dialog.lpstrFile = buffer.as_mut_ptr();
        dialog.nMaxFile = buffer.len() as u32;
        dialog.Flags = OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;

        if save {
            dialog.Flags |= OFN_OVERWRITEPROMPT;
        } else {
            dialog.Flags |= OFN_FILEMUSTEXIST;
        }

        let result = unsafe {
            if save {
                GetSaveFileNameW(&mut dialog)
            } else {
                GetOpenFileNameW(&mut dialog)
            }
        };

        if result == 0 {
            let error = unsafe { CommDlgExtendedError() };

            if error == 0 {
                // 사용자가 Cancel을 누름
                return Ok(String::new());
            }

            return Err(format!("File dialog error: {error}"));
        }

        let length = buffer
            .iter()
            .position(|&ch| ch == 0)
            .ok_or("Invalid file dialog result")?;

        String::from_utf16(&buffer[..length]).map_err(|_| "File path is not valid UTF-16".into())
    }
}
