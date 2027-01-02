use super::{controls::ControlKind, native::GuiRuntime};

use std::{mem::zeroed, sync::OnceLock};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

static RICH_EDIT: OnceLock<Result<(), String>> = OnceLock::new();

// RichTextBox 초기화
pub(super) fn init_rich_edit() -> Result<(), String> {
    RICH_EDIT
        .get_or_init(|| {
            let name: Vec<u16> = "Msftedit.dll\0".encode_utf16().collect();

            let module = unsafe {
                LoadLibraryExW(
                    name.as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_SYSTEM32,
                )
            };

            if module.is_null() {
                return Err("Cannot load RichEdit".into());
            }

            Ok(())
        })
        .clone()
}

// 자식 Control 메시지를 Form으로 전달
unsafe extern "system" fn container_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    subclass_id: usize,
    root: usize,
) -> LRESULT {
    if matches!(
        msg,
        WM_COMMAND | WM_NOTIFY | WM_CONTEXTMENU | WM_HSCROLL | WM_VSCROLL
    ) {
        return unsafe { SendMessageW(root as HWND, msg, wp, lp) };
    }

    if msg == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(hwnd, Some(container_proc), subclass_id);
        }
    }

    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

pub(super) fn attach_container(hwnd: HWND, root: HWND) -> Result<(), String> {
    let result = unsafe { SetWindowSubclass(hwnd, Some(container_proc), 1, root as usize) };

    if result == 0 {
        return Err("Cannot subclass container".into());
    }

    Ok(())
}

// RGB -> Windows COLORREF
fn rgb(value: u32) -> u32 {
    ((value & 0xff) << 16) | (value & 0xff00) | ((value >> 16) & 0xff)
}

#[repr(C)]
struct CharFormatW {
    size: u32,
    mask: u32,
    effects: u32,
    height: i32,
    offset: i32,
    color: u32,
    charset: u8,
    pitch_family: u8,
    face: [u16; 32],
}

impl GuiRuntime {
    pub(super) fn container_hwnd(&mut self, id: u16) -> Result<HWND, String> {
        if id == 0 {
            return self.hwnd.ok_or("Missing form".into());
        }

        let control = self.get_control(id)?;

        if !matches!(control.kind, ControlKind::Panel | ControlKind::GroupBox) {
            return Err("Parent must be Panel or GroupBox".into());
        }

        Ok(control.hwnd)
    }

    pub(super) fn container_size(&mut self, id: u16) -> Result<(i32, i32), String> {
        let hwnd = self.container_hwnd(id)?;

        let mut r: RECT = unsafe { zeroed() };

        if (unsafe { GetClientRect(hwnd, &mut r) }) == 0 {
            return Err("Cannot read container size".into());
        }

        Ok((r.right - r.left, r.bottom - r.top))
    }

    pub(crate) fn control_parent(&mut self, id: u16) -> Result<u16, String> {
        Ok(self.get_control(id)?.parent)
    }

    pub(crate) fn control_exists(&mut self, id: u16) -> bool {
        self.get_control(id).is_ok()
    }

    // 자식 Control까지 모두 삭제
    pub(crate) fn remove_control(&mut self, id: u16) -> Result<(Vec<u16>, Vec<u16>), String> {
        let root = self.get_control(id)?.hwnd;

        let mut ids = vec![id];
        let mut i = 0;

        while i < ids.len() {
            let parent = ids[i];

            ids.extend(
                self.controls
                    .iter()
                    .filter(|(_, c)| c.parent == parent)
                    .map(|(&child, _)| child),
            );

            i += 1;
        }

        let handles: Vec<_> = ids
            .iter()
            .filter_map(|id| self.controls.get(id).map(|c| c.hwnd))
            .collect();

        let commands: Vec<_> = self
            .extra_controls
            .toolbar_buttons
            .iter()
            .filter(|(_, owner)| ids.contains(owner))
            .map(|(&cmd, _)| cmd)
            .collect();

        if (unsafe { DestroyWindow(root) }) == 0 {
            return Err("Cannot destroy control".into());
        }

        self.forget_control_events(&handles, &commands);

        for &id in &ids {
            self.controls.remove(&id);
            self.forget_layout(id);
            self.forget_advanced_control(id);
            self.forget_extra_control(id);
            self.forget_designer_control(id);
        }

        Ok((ids, commands))
    }

    // ScrollBar
    fn scroll_handle(&mut self, id: u16) -> Result<HWND, String> {
        let c = self.get_control(id)?;

        if !matches!(c.kind, ControlKind::HScrollBar | ControlKind::VScrollBar) {
            return Err("Expected ScrollBar".into());
        }

        Ok(c.hwnd)
    }

    pub(crate) fn scroll_range(&mut self, id: u16, min: i32, max: i32) -> Result<(), String> {
        let hwnd = self.scroll_handle(id)?;

        if min >= max {
            return Err("Invalid scroll range".into());
        }

        unsafe {
            SendMessageW(hwnd, 0x00e6, min as usize, max as isize);
        }

        Ok(())
    }

    pub(crate) fn scroll_set(&mut self, id: u16, pos: i32) -> Result<(), String> {
        let hwnd = self.scroll_handle(id)?;

        let (min, max) = scroll_limits(hwnd);

        if !(min..=max).contains(&pos) {
            return Err("Scroll value out of range".into());
        }

        unsafe {
            SendMessageW(hwnd, 0x00e0, pos as usize, 1);
        }

        Ok(())
    }

    pub(crate) fn scroll_get(&mut self, id: u16) -> Result<i32, String> {
        let hwnd = self.scroll_handle(id)?;

        Ok((unsafe { SendMessageW(hwnd, 0x00e1, 0, 0) }) as i32)
    }

    pub(super) fn handle_scroll(&mut self, child: HWND, request: u16, track: i32) -> Option<u16> {
        let id = self
            .controls
            .iter()
            .find(|(_, c)| {
                c.hwnd == child
                    && matches!(c.kind, ControlKind::HScrollBar | ControlKind::VScrollBar)
            })
            .map(|(&id, _)| id)?;

        let old = self.scroll_get(id).ok()?;
        let (min, max) = scroll_limits(child);

        let value = (match request {
            0 => old - 1,
            1 => old + 1,

            2 => old - 10,
            3 => old + 10,

            4 | 5 => track,

            6 => min,
            7 => max,

            _ => {
                return None;
            }
        })
        .clamp(min, max);

        if value == old {
            return None;
        }

        self.scroll_set(id, value).ok()?;

        Some(id)
    }

    // Text editing
    fn edit_handle(&mut self, id: u16) -> Result<HWND, String> {
        let c = self.get_control(id)?;

        if !matches!(
            c.kind,
            ControlKind::TextBox
                | ControlKind::MultiLineTextBox
                | ControlKind::RichTextBox
                | ControlKind::CodeEditor
        ) {
            return Err("Expected editable text control".into());
        }

        Ok(c.hwnd)
    }

    pub(crate) fn edit_select(&mut self, id: u16, start: i32, end: i32) -> Result<(), String> {
        let hwnd = self.edit_handle(id)?;

        unsafe {
            // EM_SETSEL
            SendMessageW(hwnd, 0x00b1, start as usize, end as isize);
        }

        Ok(())
    }

    pub(crate) fn edit_action(&mut self, id: u16, action: &str) -> Result<(), String> {
        let hwnd = self.edit_handle(id)?;

        let msg = match action.to_ascii_uppercase().as_str() {
            "COPY" => WM_COPY,
            "CUT" => WM_CUT,
            "PASTE" => WM_PASTE,
            "UNDO" => WM_UNDO,
            "CLEAR" => WM_CLEAR,

            "SELECTALL" => {
                return self.edit_select(id, 0, -1);
            }

            _ => {
                return Err("Unknown edit action".into());
            }
        };

        unsafe {
            SendMessageW(hwnd, msg, 0, 0);
        }

        Ok(())
    }

    // RichTextBox
    fn rich_handle(&mut self, id: u16) -> Result<HWND, String> {
        let c = self.get_control(id)?;

        if !matches!(c.kind, ControlKind::RichTextBox | ControlKind::CodeEditor) {
            return Err("Expected RichTextBox".into());
        }

        Ok(c.hwnd)
    }

    pub(crate) fn rich_format(
        &mut self,
        id: u16,
        font: &str,
        size: i32,
        color: u32,
        bold: bool,
        italic: bool,
        underline: bool,
    ) -> Result<(), String> {
        let hwnd = self.rich_handle(id)?;

        let face: Vec<u16> = font.encode_utf16().collect();

        if face.is_empty() || face.len() >= 32 || face.contains(&0) {
            return Err("Invalid font name".into());
        }

        let mut cf: CharFormatW = unsafe { zeroed() };

        cf.size = std::mem::size_of::<CharFormatW>() as u32;

        cf.mask = 0xe0000007;

        cf.effects = (bold as u32) | ((italic as u32) << 1) | ((underline as u32) << 2);

        cf.height = size * 20;
        cf.color = rgb(color);

        cf.face[..face.len()].copy_from_slice(&face);

        let result = unsafe { SendMessageW(hwnd, WM_USER + 68, 1, &cf as *const _ as isize) };

        if result == 0 {
            return Err("Cannot apply rich text formatting".into());
        }

        Ok(())
    }

    pub(crate) fn rich_back_color(&mut self, id: u16, color: u32) -> Result<(), String> {
        let hwnd = self.rich_handle(id)?;

        unsafe {
            SendMessageW(hwnd, WM_USER + 67, 0, rgb(color) as isize);
        }

        Ok(())
    }
}

fn scroll_limits(hwnd: HWND) -> (i32, i32) {
    let mut min = 0i32;
    let mut max = 100i32;

    unsafe {
        SendMessageW(
            hwnd,
            0x00e3,
            &mut min as *mut i32 as usize,
            &mut max as *mut i32 as isize,
        );
    }

    (min, max)
}
