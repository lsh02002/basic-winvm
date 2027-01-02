use super::{
    controls::ControlKind,
    native::GuiRuntime,
    studio::{editor_text, range, select},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
};

const LIMIT: usize = 512 * 1024;

fn replace_document(hwnd: HWND, text: &str) -> Result<(), String> {
    if text.contains('\0') || text.len() > LIMIT {
        return Err("Editor source exceeds 512 KiB or contains NUL".into());
    }
    let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
    let mut units: Vec<u16> = normalized.encode_utf16().collect();
    let len = units.len() as i32;
    let old = range(hwnd).start.clamp(0, len);
    units.push(0);
    select(hwnd, 0, -1);
    unsafe {
        SendMessageW(hwnd, 0x00c2, 1, units.as_ptr() as isize);
    } // EM_REPLACESEL
    select(hwnd, old, old);
    // Confirm native control accepted complete text.
    if editor_text(hwnd)? != units[..units.len() - 1] {
        unsafe {
            SendMessageW(hwnd, WM_UNDO, 0, 0);
        }
        return Err("Editor did not accept full replacement".into());
    }
    Ok(())
}

// Analyze leading block keywords only; preserve all non-leading code text.
fn code_words(line: &str) -> Vec<String> {
    let mut text = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        if ch == '"' {
            quoted = !quoted;
            text.push(' ');
        } else if !quoted && ch == '\'' {
            break;
        } else if quoted {
            text.push(' ');
        } else {
            text.push(ch);
        }
    }
    text.split_ascii_whitespace()
        .map(str::to_ascii_uppercase)
        .collect()
}

fn format_indent(source: &str) -> Result<String, String> {
    let mut result = String::new();
    let mut depth: usize = 0;
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    for (i, raw) in normalized.split('\n').enumerate() {
        if i != 0 {
            result.push('\r');
        }
        let line = raw.trim_start_matches([' ', '\t']);
        if line.trim().is_empty() {
            continue;
        }
        let words = code_words(line);
        let first = words.first().map(String::as_str).unwrap_or("");
        let second = words.get(1).map(String::as_str).unwrap_or("");
        let middle = matches!(first, "ELSE" | "CATCH" | "FINALLY");
        let close = matches!(first, "NEXT" | "WEND" | "LOOP")
            || (first == "END"
                && matches!(
                    second,
                    "IF" | "SUB"
                        | "FUNCTION"
                        | "MODULE"
                        | "TYPE"
                        | "STRUCT"
                        | "CLASS"
                        | "PROPERTY"
                        | "TRY"
                        | "BLOCK"
                        | "SELECT"
                ));
        if close || middle {
            depth = depth.saturating_sub(1);
        }
        if result
            .len()
            .saturating_add(depth.min(64) * 4)
            .saturating_add(line.len())
            > LIMIT
        {
            return Err("Indented source exceeds 512 KiB".into());
        }
        result.push_str(&" ".repeat(depth.min(64) * 4));
        result.push_str(line);
        let open = matches!(
            first,
            "SUB"
                | "FUNCTION"
                | "MODULE"
                | "TYPE"
                | "STRUCT"
                | "CLASS"
                | "PROPERTY"
                | "TRY"
                | "BLOCK"
                | "FOR"
                | "WHILE"
                | "DO"
                | "SELECT"
        ) || (first == "ASYNC" && second == "FUNCTION")
            || (first == "IF" && words.last().is_some_and(|x| x == "THEN"));
        if open || middle {
            depth += 1;
        }
    }
    if result.len() > LIMIT {
        return Err("Indented source exceeds 512 KiB".into());
    }
    Ok(result)
}

impl GuiRuntime {
    pub(crate) fn list_reset(&mut self, id: u16) -> Result<(), String> {
        let control = self.get_control(id)?;
        let message = match control.kind {
            ControlKind::ListBox => LB_RESETCONTENT,
            ControlKind::ComboBox => CB_RESETCONTENT,
            _ => {
                return Err("Expected ListBox or ComboBox".into());
            }
        };
        unsafe {
            SendMessageW(control.hwnd, message, 0, 0);
        }
        Ok(())
    }

    pub(crate) fn editor_find(&mut self, id: u16, needle: &str) -> Result<bool, String> {
        if needle.is_empty() || needle.contains('\0') {
            return Err("Empty or invalid search".into());
        }
        let hwnd = self.editor_handle(id)?;
        let text = editor_text(hwnd)?;
        let target: Vec<u16> = needle.encode_utf16().collect();
        let start = range(hwnd).end.max(0) as usize;
        let start = start.min(text.len());
        let found = text[start..]
            .windows(target.len())
            .position(|w| w == target.as_slice())
            .map(|p| p + start)
            .or_else(|| {
                text.windows(target.len())
                    .position(|w| w == target.as_slice())
            });
        if let Some(pos) = found {
            select(hwnd, pos as i32, (pos + target.len()) as i32);
            unsafe {
                SetFocus(hwnd);
                SendMessageW(hwnd, 0x00b7, 0, 0); // EM_SCROLLCARET
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn editor_replace_all(
        &mut self,
        id: u16,
        needle: &str,
        replacement: &str,
    ) -> Result<usize, String> {
        if needle.is_empty() || needle.contains('\0') || replacement.contains('\0') {
            return Err("Empty or invalid search/replacement".into());
        }
        let hwnd = self.editor_handle(id)?;
        let source = String::from_utf16(&editor_text(hwnd)?).map_err(|_| "Invalid UTF-16")?;
        let count = source.matches(needle).count();
        if count == 0 {
            return Ok(0);
        }
        let size = source
            .len()
            .checked_sub(count * needle.len())
            .and_then(|n| {
                count
                    .checked_mul(replacement.len())
                    .and_then(|r| n.checked_add(r))
            })
            .ok_or("Replacement too large")?;
        if size > LIMIT {
            return Err("Replacement exceeds 512 KiB".into());
        }
        let result = source.replace(needle, replacement);
        replace_document(hwnd, &result)?;
        Ok(count)
    }

    pub(crate) fn editor_indent(&mut self, id: u16) -> Result<(), String> {
        let hwnd = self.editor_handle(id)?;
        let source = String::from_utf16(&editor_text(hwnd)?).map_err(|_| "Invalid UTF-16")?;
        let formatted = format_indent(&source)?;
        if source != formatted {
            replace_document(hwnd, &formatted)?;
        }
        Ok(())
    }

    pub(crate) fn editor_lock_close(&mut self) -> Result<(), String> {
        let hwnd = self.hwnd.ok_or("Missing editor window")?;
        unsafe {
            let menu = GetSystemMenu(hwnd, 0);
            if menu.is_null()
                || (EnableMenuItem(menu, SC_CLOSE, MF_BYCOMMAND | MF_GRAYED) as u32) == u32::MAX
            {
                return Err("Cannot disable editor close button".into());
            }
            DrawMenuBar(hwnd);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indent_preserves_strings_and_comments() {
        let src =
            "Sub X()\nIf True Then ' test\nPrint \"End If\"\nElse\nPrint \"x\"\nEnd If\nEnd Sub\n";
        assert_eq!(
            format_indent(src).unwrap(),
            "Sub X()\r    If True Then ' test\r        Print \"End If\"\r    Else\r        Print \"x\"\r    End If\rEnd Sub\r"
        );
    }
    #[test]
    fn indent_is_idempotent() {
        let x = format_indent("Async Function A() As Integer\nReturn 4\nEnd Function").unwrap();
        assert_eq!(format_indent(&x).unwrap(), x);
    }
}
