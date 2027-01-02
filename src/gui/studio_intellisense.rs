use super::{
    native::GuiRuntime,
    studio::{editor_text, range, select},
};
use crate::compiler::intellisense::{self, Suggestions, Symbol};
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*};

impl GuiRuntime {
    pub(crate) fn editor_suggest(
        &mut self,
        id: u16,
        other: &[String],
        show_all: bool,
    ) -> Result<Suggestions, String> {
        let hwnd = self.editor_handle(id)?;
        let text = editor_text(hwnd)?;
        let r = range(hwnd);
        if r.start != r.end {
            return Ok(Suggestions {
                items: Vec::new(),
                hint: String::new(),
                stamp: String::new(),
            });
        }
        intellisense::suggest(&text, r.start.max(0) as usize, other, show_all)
    }

    pub(crate) fn editor_outline(&mut self, id: u16) -> Result<Vec<Symbol>, String> {
        let hwnd = self.editor_handle(id)?;
        let source =
            String::from_utf16(&editor_text(hwnd)?).map_err(|_| "Invalid editor UTF-16")?;
        Ok(intellisense::outline(&source))
    }

    pub(crate) fn editor_complete(
        &mut self,
        id: u16,
        name: &str,
        stamp: &str,
    ) -> Result<(), String> {
        if name.is_empty()
            || name.len() > 128
            || !name
                .as_bytes()
                .first()
                .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$' | b'%' | b'!' | b'#'))
        {
            return Err("Invalid completion name".into());
        }
        let hwnd = self.editor_handle(id)?;
        let before = editor_text(hwnd)?;
        let r = range(hwnd);
        let caret = r.start.max(0) as usize;
        if r.start != r.end || stamp != intellisense::stamp(&before, caret) {
            return Err("Editor changed; use Suggest again".into());
        }
        let ctx = intellisense::context(&before, caret)?;
        if !ctx.valid
            || !name
                .to_ascii_uppercase()
                .starts_with(&ctx.prefix.to_ascii_uppercase())
        {
            return Err("Completion no longer matches prefix".into());
        }

        let mut inserted: Vec<u16> = name.encode_utf16().collect();
        let mut expected = before.clone();
        drop(expected.splice(ctx.start..ctx.end, inserted.iter().copied()));
        if expected.len() > 524288 || String::from_utf16_lossy(&expected).len() > 512 * 1024 {
            return Err("Source exceeds 512 KiB".into());
        }
        inserted.push(0);
        select(hwnd, ctx.start as i32, ctx.end as i32);
        unsafe {
            SendMessageW(hwnd, 0x00c2, 1, inserted.as_ptr() as isize);
        }
        let actual = editor_text(hwnd)?;
        if actual != expected {
            if actual != before {
                unsafe {
                    SendMessageW(hwnd, WM_UNDO, 0, 0);
                }
            }
            select(hwnd, r.start, r.end);
            return Err("Editor rejected completion".into());
        }
        let pos = (ctx.start + inserted.len() - 1) as i32;
        select(hwnd, pos, pos);
        unsafe {
            SetFocus(hwnd);
            SendMessageW(hwnd, 0x00b7, 0, 0);
        }
        Ok(())
    }
}
