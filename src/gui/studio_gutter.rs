use super::{controls::ControlKind, native::GuiRuntime, studio::select};

use std::{cell::RefCell, collections::HashSet, mem::zeroed, ptr::null};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::{
        Input::KeyboardAndMouse::SetFocus,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

thread_local! {
    static BOUND: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
}

fn reserve_binding(editor: HWND, gutter: HWND) -> bool {
    BOUND.with(|bound| {
        let mut bound = bound.borrow_mut();

        if bound.contains(&(editor as usize)) || bound.contains(&(gutter as usize)) {
            return false;
        }

        bound.insert(editor as usize);
        bound.insert(gutter as usize);

        true
    })
}

fn forget_binding(editor: HWND, gutter: HWND) {
    BOUND.with(|bound| {
        let mut bound = bound.borrow_mut();

        bound.remove(&(editor as usize));
        bound.remove(&(gutter as usize));
    });
}

const SUBCLASS: usize = 51;
const EM_GETLINECOUNT: u32 = 0x00ba;
const EM_LINEINDEX: u32 = 0x00bb;
const EM_GETFIRSTVISIBLELINE: u32 = 0x00ce;
const EM_POSFROMCHAR: u32 = 0x00d6;
const EM_SCROLLCARET: u32 = 0x00b7;

fn count(hwnd: HWND) -> i32 {
    unsafe { SendMessageW(hwnd, EM_GETLINECOUNT, 0, 0).max(1) as i32 }
}

unsafe extern "system" fn editor_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let gutter = data as HWND;
    if msg == WM_NCDESTROY {
        forget_binding(hwnd, gutter);

        unsafe {
            RemoveWindowSubclass(hwnd, Some(editor_proc), id);
            if IsWindow(gutter) != 0 {
                RemoveWindowSubclass(gutter, Some(gutter_proc), SUBCLASS);
                InvalidateRect(gutter, null(), 1);
            }
            return DefSubclassProc(hwnd, msg, wp, lp);
        }
    }

    // Let RichEdit perform scrolling, edits and normal drawing first.
    let result = unsafe { DefSubclassProc(hwnd, msg, wp, lp) };
    if matches!(
        msg,
        WM_PAINT
            | WM_SIZE
            | WM_VSCROLL
            | WM_MOUSEWHEEL
            | WM_KEYDOWN
            | WM_KEYUP
            | WM_CHAR
            | WM_SETTEXT
            | WM_PASTE
            | WM_CUT
            | WM_UNDO
            | EM_SCROLLCARET
            | 0x00b1
            | 0x00c2
    ) || msg == WM_USER + 55
        || msg == WM_USER + 222
    {
        unsafe {
            if IsWindow(gutter) != 0 {
                InvalidateRect(gutter, null(), 0);
            }
        }
    }
    result
}

unsafe extern "system" fn gutter_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let editor = data as HWND;
    match msg {
        WM_PAINT => {
            paint_gutter(hwnd, editor);
            return 0;
        }
        WM_ERASEBKGND => {
            return 1;
        }
        WM_NCDESTROY => unsafe {
            forget_binding(editor, hwnd);

            RemoveWindowSubclass(hwnd, Some(gutter_proc), id);
            if IsWindow(editor) != 0 {
                RemoveWindowSubclass(editor, Some(editor_proc), SUBCLASS);
            }
        },
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

fn paint_gutter(hwnd: HWND, editor: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        if dc.is_null() {
            EndPaint(hwnd, &ps);
            return;
        }
        let mut rect: RECT = zeroed();
        GetClientRect(hwnd, &mut rect);
        let brush = CreateSolidBrush(0xf0f0f0);
        if !brush.is_null() {
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
        }
        if IsWindow(editor) != 0 {
            let font = SendMessageW(editor, WM_GETFONT, 0, 0) as HFONT;
            let old_font = if font.is_null() {
                SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT))
            } else {
                SelectObject(dc, font)
            };
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x777777);
            SetTextAlign(dc, TA_RIGHT | TA_TOP);

            let mut metrics: TEXTMETRICW = zeroed();
            let row_height = if GetTextMetricsW(dc, &mut metrics) != 0 {
                metrics.tmHeight.max(1)
            } else {
                16
            };

            let mut offset = POINT { x: 0, y: 0 };
            ClientToScreen(editor, &mut offset);
            ScreenToClient(hwnd, &mut offset);

            let first = SendMessageW(editor, EM_GETFIRSTVISIBLELINE, 0, 0)
                .clamp(0, (count(editor) - 1) as isize) as i32;
            let end = count(editor).min(first.saturating_add(4096));

            for line in first..end {
                let cp = SendMessageW(editor, EM_LINEINDEX, line as usize, 0);
                if cp < 0 {
                    break;
                }
                // Msftedit (RichEdit 4.1+) uses POINT coordinates.
                let mut p = POINT {
                    x: i32::MIN,
                    y: i32::MIN,
                };
                SendMessageW(editor, EM_POSFROMCHAR, &mut p as *mut _ as usize, cp);
                let y = if p.y == i32::MIN {
                    offset
                        .y
                        .saturating_add((line - first).saturating_mul(row_height))
                } else {
                    offset.y.saturating_add(p.y)
                };
                if y >= rect.bottom {
                    break;
                }
                if y.saturating_add(row_height) < 0 {
                    continue;
                }
                let text: Vec<u16> = (line + 1).to_string().encode_utf16().collect();
                TextOutW(
                    dc,
                    (rect.right - 6).max(0),
                    y,
                    text.as_ptr(),
                    text.len() as i32,
                );
            }
            if !old_font.is_null() && (old_font as isize) != -1 {
                SelectObject(dc, old_font);
            }
        }
        EndPaint(hwnd, &ps);
    }
}

impl GuiRuntime {
    pub(crate) fn editor_gutter(&mut self, editor_id: u16, gutter_id: u16) -> Result<(), String> {
        let editor = self.editor_handle(editor_id)?;

        let gutter = self.get_control(gutter_id)?;

        let owner = self.get_control(editor_id)?.parent;

        if gutter.kind != ControlKind::Label || gutter.parent != owner {
            return Err("Gutter must be a Label sharing the CodeEditor parent".into());
        }

        if !reserve_binding(editor, gutter.hwnd) {
            return Err("Editor or gutter already bound".into());
        }

        unsafe {
            if SetWindowSubclass(gutter.hwnd, Some(gutter_proc), SUBCLASS, editor as usize) == 0 {
                forget_binding(editor, gutter.hwnd);

                return Err("Cannot attach line number gutter".into());
            }

            if SetWindowSubclass(editor, Some(editor_proc), SUBCLASS, gutter.hwnd as usize) == 0 {
                RemoveWindowSubclass(gutter.hwnd, Some(gutter_proc), SUBCLASS);

                forget_binding(editor, gutter.hwnd);

                return Err("Cannot attach editor scroll tracking".into());
            }

            InvalidateRect(gutter.hwnd, null(), 0);
        }

        Ok(())
    }

    pub(crate) fn editor_line_count(&mut self, id: u16) -> Result<i32, String> {
        Ok(count(self.editor_handle(id)?))
    }

    pub(crate) fn editor_goto_line(&mut self, id: u16, line: i32) -> Result<(), String> {
        let hwnd = self.editor_handle(id)?;
        if line < 1 || line > count(hwnd) {
            return Err(format!("Line out of range (1 to {})", count(hwnd)));
        }
        let cp = unsafe { SendMessageW(hwnd, EM_LINEINDEX, (line - 1) as usize, 0) };
        if cp < 0 {
            return Err("Cannot locate line".into());
        }
        select(hwnd, cp as i32, cp as i32);
        unsafe {
            SetFocus(hwnd);
            SendMessageW(hwnd, EM_SCROLLCARET, 0, 0);
        }
        Ok(())
    }
}
