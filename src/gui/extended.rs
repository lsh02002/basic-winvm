use super::{controls::ControlKind, native::GuiRuntime};

use std::{
    collections::{HashMap, HashSet},
    io,
    mem::size_of,
    ptr::null_mut,
};

use windows_sys::Win32::UI::{
    Controls::{
        InitCommonControlsEx, ICC_PROGRESS_CLASS, INITCOMMONCONTROLSEX, PBM_GETPOS, PBM_SETPOS,
        PBM_SETRANGE32,
    },
    WindowsAndMessaging::*,
};

#[derive(Default)]
pub(super) struct ExtraState {
    menu_bar: Option<HMENU>,

    menus: HashMap<String, HMENU>,

    pub(super) menu_ids: HashSet<u16>,

    pub(super) timers: HashSet<u16>,
}

fn wide(text: &str) -> Result<Vec<u16>, String> {
    if text.contains('\0') {
        return Err("Invalid GUI text".into());
    }

    Ok(text.encode_utf16().chain(std::iter::once(0)).collect())
}

fn os_error() -> String {
    io::Error::last_os_error().to_string()
}

// ProgressBar 등록
pub(super) fn init_progress() -> Result<(), String> {
    let config = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,

        dwICC: ICC_PROGRESS_CLASS,
    };

    let result = unsafe { InitCommonControlsEx(&config) };

    if result == 0 {
        return Err("Cannot initialize ProgressBar".into());
    }

    Ok(())
}

impl GuiRuntime {
    pub(crate) fn set_progress(&mut self, id: u16, value: i32) -> Result<(), String> {
        let control = self.get_control(id)?;

        if control.kind != ControlKind::ProgressBar {
            return Err("Control must be a ProgressBar".into());
        }

        if !(0..=100).contains(&value) {
            return Err("Progress must be between 0 and 100".into());
        }

        unsafe {
            SendMessageW(control.hwnd, PBM_SETRANGE32, 0, 100);

            SendMessageW(control.hwnd, PBM_SETPOS, value as usize, 0);
        }

        Ok(())
    }

    pub(crate) fn get_progress(&mut self, id: u16) -> Result<i32, String> {
        let control = self.get_control(id)?;

        if control.kind != ControlKind::ProgressBar {
            return Err("Control must be a ProgressBar".into());
        }

        let value = unsafe { SendMessageW(control.hwnd, PBM_GETPOS, 0, 0) };

        Ok(value as i32)
    }

    pub(crate) fn add_menu_item(&mut self, id: u16, group: &str, text: &str) -> Result<(), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        if self.extra.menu_ids.contains(&id)
            || self.extra_controls.toolbar_buttons.contains_key(&id)
        {
            return Err(format!("Duplicate menu ID: {id}"));
        }

        if group.trim().is_empty() || text.trim().is_empty() {
            return Err("Menu names cannot be empty".into());
        }

        let hwnd = self.hwnd.ok_or("Missing window")?;

        let group_name = group.to_ascii_uppercase();

        let group_caption = wide(group)?;
        let item_caption = wide(text)?;

        unsafe {
            // 메뉴 바 최초 생성
            let menu_bar = match self.extra.menu_bar {
                Some(menu) => menu,

                None => {
                    let menu = CreateMenu();

                    if menu.is_null() {
                        return Err(os_error());
                    }

                    if SetMenu(hwnd, menu) == 0 {
                        let error = os_error();

                        DestroyMenu(menu);

                        return Err(error);
                    }

                    self.extra.menu_bar = Some(menu);

                    menu
                }
            };

            if let Some(&popup) = self.extra.menus.get(&group_name) {
                if AppendMenuW(popup, MF_STRING, id as usize, item_caption.as_ptr()) == 0 {
                    return Err(os_error());
                }
            } else {
                let popup = CreatePopupMenu();

                if popup.is_null() {
                    return Err(os_error());
                }

                if AppendMenuW(popup, MF_STRING, id as usize, item_caption.as_ptr()) == 0 {
                    let error = os_error();

                    DestroyMenu(popup);

                    return Err(error);
                }

                if AppendMenuW(menu_bar, MF_POPUP, popup as usize, group_caption.as_ptr()) == 0 {
                    let error = os_error();

                    DestroyMenu(popup);

                    return Err(error);
                }

                self.extra.menus.insert(group_name, popup);
            }

            self.extra.menu_ids.insert(id);

            DrawMenuBar(hwnd);
        }

        Ok(())
    }

    pub(crate) fn start_timer(&mut self, id: u16, interval: u32) -> Result<(), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        if interval < 10 {
            return Err("Timer interval must be at least 10 ms".into());
        }

        let hwnd = self.hwnd.ok_or("Missing window")?;

        let result = unsafe { SetTimer(hwnd, id as usize, interval, None) };

        if result == 0 {
            return Err(os_error());
        }

        self.extra.timers.insert(id);

        Ok(())
    }

    pub(crate) fn stop_timer(&mut self, id: u16) -> Result<(), String> {
        if !self.is_open() {
            return Ok(());
        }

        if !self.extra.timers.contains(&id) {
            return Ok(());
        }

        let hwnd = self.hwnd.ok_or("Missing window")?;

        let result = unsafe { KillTimer(hwnd, id as usize) };

        if result == 0 {
            return Err(os_error());
        }

        self.extra.timers.remove(&id);

        Ok(())
    }

    pub(crate) fn message_box(
        &mut self,
        title: &str,
        text: &str,
        mode: &str,
    ) -> Result<i32, String> {
        let title = wide(title)?;
        let text = wide(text)?;

        let flags = match mode.to_ascii_uppercase().as_str() {
            "OK" => MB_OK | MB_ICONINFORMATION,

            "YESNO" => MB_YESNO | MB_ICONQUESTION,

            "OKCANCEL" => MB_OKCANCEL | MB_ICONQUESTION,

            "ERROR" => MB_OK | MB_ICONERROR,

            _ => {
                return Err("Unknown MessageBox mode".into());
            }
        };

        let hwnd = if self.is_open() {
            self.hwnd.unwrap_or(null_mut())
        } else {
            null_mut()
        };

        let result = unsafe { MessageBoxW(hwnd, text.as_ptr(), title.as_ptr(), flags) };

        if result == 0 {
            return Err(os_error());
        }

        Ok(result)
    }
}
