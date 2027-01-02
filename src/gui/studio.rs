use super::{controls::ControlKind, native::GuiRuntime};

use std::mem::{size_of, zeroed};

use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::InvalidateRect,
    UI::WindowsAndMessaging::*,
};

#[repr(C)]
struct Range {
    start: i32,
    end: i32,
}

#[repr(C)]
struct GetTextEx {
    cb: u32,
    flags: u32,
    codepage: u32,
    default_char: *const u8,
    used_default: *mut i32,
}

#[repr(C)]
struct CharFormat {
    size: u32,
    mask: u32,
    effects: u32,
    height: i32,
    offset: i32,
    color: u32,
    charset: u8,
    pitch: u8,
    face: [u16; 32],
}

fn is_word(c: u16) -> bool {
    c <= 127 && ((c as u8).is_ascii_alphanumeric() || c == 95 || c == 36)
}

fn is_keyword(word: &str) -> bool {
    word.starts_with("GUI")
        || word.starts_with("STUDIO")
        || matches!(
            word,
            "DIM"
                | "CONST"
                | "AS"
                | "INTEGER"
                | "DOUBLE"
                | "SINGLE"
                | "STRING"
                | "BOOLEAN"
                | "TRUE"
                | "FALSE"
                | "IF"
                | "THEN"
                | "ELSE"
                | "END"
                | "FOR"
                | "TO"
                | "STEP"
                | "NEXT"
                | "WHILE"
                | "WEND"
                | "DO"
                | "LOOP"
                | "SUB"
                | "FUNCTION"
                | "RETURN"
                | "CALL"
                | "CLASS"
                | "STRUCT"
                | "TYPE"
                | "NEW"
                | "ME"
                | "PROPERTY"
                | "GET"
                | "SET"
                | "EVENT"
                | "RAISEEVENT"
                | "ADDHANDLER"
                | "REMOVEHANDLER"
                | "ADDRESSOF"
                | "TRY"
                | "CATCH"
                | "FINALLY"
                | "THROW"
                | "IMPORT"
                | "MODULE"
                | "ASYNC"
                | "AWAIT"
                | "LIST"
                | "DICTIONARY"
                | "LAMBDA"
                | "AND"
                | "OR"
                | "NOT"
                | "PRINT"
                | "INPUT"
                | "OPEN"
                | "CLOSE"
                | "SELECT"
                | "CASE"
                | "BLOCK"
        )
}

// UTF-16 기준으로 강조할 범위를 계산
fn spans(text: &[u16]) -> Vec<(i32, i32, u32)> {
    let mut out = Vec::new();
    let mut i = 0;

    while i < text.len() {
        let start = i;
        let ch = text[i];

        let color = if ch == 39 {
            // 주석
            while i < text.len() && !matches!(text[i], 10 | 13) {
                i += 1;
            }

            0x008000
        } else if ch == 34 {
            // 문자열
            i += 1;

            while i < text.len() && !matches!(text[i], 10 | 13) {
                let c = text[i];
                i += 1;

                if c == 34 {
                    break;
                }
            }

            0x2525a3
        } else if is_word(ch) {
            while i < text.len() && is_word(text[i]) {
                i += 1;
            }

            let word = String::from_utf16_lossy(&text[start..i]).to_ascii_uppercase();

            if word == "REM" {
                while i < text.len() && !matches!(text[i], 10 | 13) {
                    i += 1;
                }

                0x008000
            } else if (48..=57).contains(&ch) {
                // 숫자
                0x806000
            } else if is_keyword(&word) {
                // 예약어
                0xb02050
            } else {
                continue;
            }
        } else {
            i += 1;
            continue;
        };

        out.push((start as i32, i as i32, color));
    }

    out
}

fn range(hwnd: HWND) -> Range {
    let mut r = Range { start: 0, end: 0 };

    unsafe {
        SendMessageW(hwnd, WM_USER + 52, 0, &mut r as *mut _ as isize);
    }

    r
}

fn select(hwnd: HWND, start: i32, end: i32) {
    let r = Range { start, end };

    unsafe {
        SendMessageW(hwnd, WM_USER + 55, 0, &r as *const _ as isize);
    }
}

fn color(hwnd: HWND, rgb: u32) -> Result<(), String> {
    let mut cf: CharFormat = unsafe { zeroed() };

    cf.size = size_of::<CharFormat>() as u32;
    cf.mask = 0x40000000;
    cf.color = rgb;

    let result = unsafe { SendMessageW(hwnd, WM_USER + 68, 1, &cf as *const _ as isize) };

    if result == 0 {
        return Err("Cannot color source code".into());
    }

    Ok(())
}

impl GuiRuntime {
    fn editor_handle(&mut self, id: u16) -> Result<HWND, String> {
        let c = self.get_control(id)?;

        if c.kind != ControlKind::CodeEditor {
            return Err("Expected CodeEditor".into());
        }

        Ok(c.hwnd)
    }

    pub(crate) fn editor_position(&mut self, id: u16) -> Result<String, String> {
        let hwnd = self.editor_handle(id)?;
        let cp = range(hwnd).start;

        unsafe {
            let line = SendMessageW(hwnd, WM_USER + 54, 0, cp as isize);

            if line < 0 {
                return Err("Cannot read editor line".into());
            }

            let first = SendMessageW(hwnd, 0x00bb, line as usize, 0);

            if first < 0 {
                return Err("Cannot read editor column".into());
            }

            Ok(format!(
                "Ln {}, Col {}",
                line + 1,
                (cp as isize) - first + 1
            ))
        }
    }

    pub(crate) fn basic_highlight(&mut self, id: u16) -> Result<(), String> {
        let hwnd = self.editor_handle(id)?;

        unsafe {
            let len = GetWindowTextLengthW(hwnd);

            if !(0..=1_000_000).contains(&len) {
                return Err("Invalid editor text length".into());
            }

            if len == 0 {
                return Ok(());
            }

            let mut text = vec![0u16; len as usize + 1];

            let request = GetTextEx {
                cb: (text.len() * 2) as u32,
                flags: 0,
                codepage: 1200,
                default_char: std::ptr::null(),
                used_default: std::ptr::null_mut(),
            };

            let n = SendMessageW(
                hwnd,
                WM_USER + 94,
                &request as *const _ as usize,
                text.as_mut_ptr() as isize,
            );

            if n < 0 || (n as usize) >= text.len() {
                return Err("Cannot read editor".into());
            }

            let colors = spans(&text[..n as usize]);

            if colors.len() > 10000 {
                return Err("Too many tokens to highlight".into());
            }

            let old = range(hwnd);

            let modified = SendMessageW(hwnd, 0x00b8, 0, 0);

            let mut point: POINT = zeroed();

            SendMessageW(hwnd, WM_USER + 221, 0, &mut point as *mut _ as isize);

            // 화면 깜빡임 방지
            SendMessageW(hwnd, WM_SETREDRAW, 0, 0);

            let result = (|| {
                select(hwnd, 0, -1);
                color(hwnd, 0x202020)?;

                for (start, end, ink) in colors {
                    select(hwnd, start, end);
                    color(hwnd, ink)?;
                }

                Ok(())
            })();

            // 기존 커서 및 스크롤 위치 복원
            select(hwnd, old.start, old.end);

            SendMessageW(hwnd, 0x00b9, modified as usize, 0);

            SendMessageW(hwnd, WM_USER + 222, 0, &point as *const _ as isize);

            SendMessageW(hwnd, WM_SETREDRAW, 1, 0);

            InvalidateRect(hwnd, std::ptr::null(), 1);

            result
        }
    }
}
