use super::{
    controls::{Control, ControlKind},
    native::GuiRuntime,
};

use std::{
    collections::HashMap,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HANDLE, POINT, SYSTEMTIME},
    Graphics::Gdi::DeleteObject,
    UI::{
        Controls::*,
        Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled},
        WindowsAndMessaging::*,
    },
};

// Bitmap 리소스 관리
struct ImageHandles {
    loaded: HANDLE,
    displayed: HANDLE,
}

impl Drop for ImageHandles {
    fn drop(&mut self) {
        unsafe {
            if !self.displayed.is_null() && self.displayed != self.loaded {
                DeleteObject(self.displayed);
            }

            if !self.loaded.is_null() {
                DeleteObject(self.loaded);
            }
        }
    }
}

#[derive(Default)]
pub(super) struct ExtraControls {
    // Button ID -> Toolbar ID
    pub(super) toolbar_buttons: HashMap<u16, u16>,

    // ContextMenu ID -> Items
    menus: HashMap<u16, Vec<(u16, String)>>,

    // ImageBox ID -> Bitmap
    images: HashMap<u16, ImageHandles>,
}

fn wide(text: &str) -> Result<Vec<u16>, String> {
    if text.contains('\0') || text.encode_utf16().count() > 4095 {
        return Err("Invalid or oversized control text".into());
    }

    Ok(text.encode_utf16().chain(std::iter::once(0)).collect())
}

// 추가 Common Controls 초기화
pub(super) fn init_extra_controls() -> Result<(), String> {
    let config = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,

        dwICC: ICC_BAR_CLASSES | ICC_DATE_CLASSES,
    };

    if (unsafe { InitCommonControlsEx(&config) }) == 0 {
        return Err("Cannot initialize extra controls".into());
    }

    Ok(())
}

// 날짜 문자열 분석
fn parse_date(text: &str) -> Result<SYSTEMTIME, String> {
    let mut parts = text.split('-');

    let invalid = || "Invalid date; expected YYYY-MM-DD".to_string();

    let year = parts
        .next()
        .ok_or_else(invalid)?
        .parse::<u16>()
        .map_err(|_| invalid())?;

    let month = parts
        .next()
        .ok_or_else(invalid)?
        .parse::<u16>()
        .map_err(|_| invalid())?;

    let day = parts
        .next()
        .ok_or_else(invalid)?
        .parse::<u16>()
        .map_err(|_| invalid())?;

    if parts.next().is_some() || !(1601..=9999).contains(&year) || !(1..=12).contains(&month) {
        return Err(invalid());
    }

    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);

    let max = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };

    if day == 0 || day > max {
        return Err(invalid());
    }

    let mut date: SYSTEMTIME = unsafe { zeroed() };

    date.wYear = year;
    date.wMonth = month;
    date.wDay = day;

    Ok(date)
}

impl GuiRuntime {
    fn extra_control(&mut self, id: u16, kind: ControlKind) -> Result<Control, String> {
        let control = self.get_control(id)?;

        if control.kind != kind {
            return Err("Invalid control type".into());
        }

        Ok(control)
    }

    // Toolbar 버튼 추가
    pub(crate) fn toolbar_add_button(
        &mut self,
        toolbar: u16,
        id: u16,
        text: &str,
    ) -> Result<(), String> {
        let hwnd = self.extra_control(toolbar, ControlKind::ToolBar)?.hwnd;

        if self.extra_controls.toolbar_buttons.contains_key(&id)
            || self.extra.menu_ids.contains(&id)
        {
            return Err("Duplicate command ID".into());
        }

        let mut text = wide(text)?;

        text.push(0);

        unsafe {
            SendMessageW(hwnd, TB_BUTTONSTRUCTSIZE, size_of::<TBBUTTON>(), 0);

            let index = SendMessageW(hwnd, TB_ADDSTRINGW, 0, text.as_ptr() as isize);

            if index < 0 {
                return Err("Cannot add toolbar text".into());
            }

            let mut button: TBBUTTON = zeroed();

            // I_IMAGENONE: 텍스트 전용 버튼
            button.iBitmap = -2;

            button.idCommand = id as i32;

            button.fsState = TBSTATE_ENABLED as u8;

            button.fsStyle = (BTNS_BUTTON | BTNS_AUTOSIZE | BTNS_SHOWTEXT) as u8;

            button.iString = index;

            if SendMessageW(hwnd, TB_ADDBUTTONSW, 1, &button as *const _ as isize) == 0 {
                return Err("Cannot add toolbar button".into());
            }
        }

        self.extra_controls.toolbar_buttons.insert(id, toolbar);

        Ok(())
    }

    // Toolbar 버튼 활성화
    pub(crate) fn toolbar_enable(
        &mut self,
        toolbar: u16,
        id: u16,
        enabled: bool,
    ) -> Result<(), String> {
        let hwnd = self.extra_control(toolbar, ControlKind::ToolBar)?.hwnd;

        if self.extra_controls.toolbar_buttons.get(&id) != Some(&toolbar) {
            return Err("Unknown toolbar button".into());
        }

        let result = unsafe {
            SendMessageW(
                hwnd,
                TB_ENABLEBUTTON,
                id as usize,
                if enabled { 1 } else { 0 },
            )
        };

        if result == 0 {
            return Err("Cannot change toolbar button state".into());
        }

        Ok(())
    }

    // StatusBar 영역 구성
    pub(crate) fn status_parts(&mut self, id: u16, spec: &str) -> Result<(), String> {
        let hwnd = self.extra_control(id, ControlKind::StatusBar)?.hwnd;

        let parts: Vec<i32> = spec
            .split(',')
            .map(|value| {
                value
                    .trim()
                    .parse::<i32>()
                    .map_err(|_| "Invalid status parts".to_string())
            })
            .collect::<Result<_, _>>()?;

        if parts.is_empty() || parts.len() > 64 {
            return Err("Invalid status parts".into());
        }

        let mut prev = 0;

        for (i, &edge) in parts.iter().enumerate() {
            if edge == -1 && i + 1 == parts.len() {
                break;
            }

            if edge <= prev || edge > 32767 {
                return Err("Status edges must increase; -1 only at end".into());
            }

            prev = edge;
        }

        if (unsafe { SendMessageW(hwnd, SB_SETPARTS, parts.len(), parts.as_ptr() as isize) }) == 0 {
            return Err("Cannot set status parts".into());
        }

        Ok(())
    }

    fn status_part(&mut self, id: u16, part: usize) -> Result<Control, String> {
        let control = self.extra_control(id, ControlKind::StatusBar)?;

        let count = unsafe { SendMessageW(control.hwnd, SB_GETPARTS, 0, 0) };

        if count <= 0 || part >= (count as usize) {
            return Err("Status part out of range".into());
        }

        Ok(control)
    }

    // StatusBar 텍스트 설정
    pub(crate) fn status_set(&mut self, id: u16, part: usize, text: &str) -> Result<(), String> {
        let hwnd = self.status_part(id, part)?.hwnd;

        let text = wide(text)?;

        if (unsafe { SendMessageW(hwnd, SB_SETTEXTW, part, text.as_ptr() as isize) }) == 0 {
            return Err("Cannot set status text".into());
        }

        Ok(())
    }

    // StatusBar 텍스트 읽기
    pub(crate) fn status_get(&mut self, id: u16, part: usize) -> Result<String, String> {
        let hwnd = self.status_part(id, part)?.hwnd;

        let length =
            ((unsafe { SendMessageW(hwnd, SB_GETTEXTLENGTHW, part, 0) }) & 0xffff) as usize;

        let mut text = vec![0u16; length + 1];

        unsafe {
            SendMessageW(hwnd, SB_GETTEXTW, part, text.as_mut_ptr() as isize);
        }

        let end = text.iter().position(|&c| c == 0).unwrap_or(length);

        Ok(String::from_utf16_lossy(&text[..end]))
    }

    // DatePicker 날짜 설정
    pub(crate) fn date_set(&mut self, id: u16, text: &str) -> Result<(), String> {
        let hwnd = self.extra_control(id, ControlKind::DatePicker)?.hwnd;

        let date = parse_date(text)?;

        if (unsafe {
            SendMessageW(
                hwnd,
                DTM_SETSYSTEMTIME,
                GDT_VALID as usize,
                &date as *const _ as isize,
            )
        }) == 0
        {
            return Err("Cannot set date".into());
        }

        Ok(())
    }

    // DatePicker 날짜 읽기
    pub(crate) fn date_get(&mut self, id: u16) -> Result<String, String> {
        let hwnd = self.extra_control(id, ControlKind::DatePicker)?.hwnd;

        let mut date: SYSTEMTIME = unsafe { zeroed() };

        let result =
            unsafe { SendMessageW(hwnd, DTM_GETSYSTEMTIME, 0, &mut date as *mut _ as isize) };

        if result != (GDT_VALID as isize) {
            return Err("Cannot read date".into());
        }

        Ok(format!(
            "{:04}-{:02}-{:02}",
            date.wYear, date.wMonth, date.wDay
        ))
    }

    // 날짜 표시 형식
    pub(crate) fn date_format(&mut self, id: u16, format: &str) -> Result<(), String> {
        let hwnd = self.extra_control(id, ControlKind::DatePicker)?.hwnd;

        let text = wide(format)?;

        if (unsafe { SendMessageW(hwnd, DTM_SETFORMATW, 0, text.as_ptr() as isize) }) == 0 {
            return Err("Cannot set date format".into());
        }

        Ok(())
    }

    // ContextMenu 아이템 등록
    pub(crate) fn context_add(&mut self, menu: u16, id: u16, text: &str) -> Result<(), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        wide(text)?;

        let items = self.extra_controls.menus.entry(menu).or_default();

        if items.len() >= 128 || items.iter().any(|(n, _)| *n == id) {
            return Err("Duplicate or excessive context menu item".into());
        }

        items.push((id, text.into()));

        Ok(())
    }

    pub(crate) fn context_clear(&mut self, menu: u16) -> Result<(), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        self.extra_controls.menus.remove(&menu);

        Ok(())
    }

    // ContextMenu 표시
    pub(crate) fn context_show(&mut self, menu: u16) -> Result<i32, String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        let hwnd = self.hwnd.ok_or("Missing window")?;

        let items = self
            .extra_controls
            .menus
            .get(&menu)
            .ok_or("Unknown context menu")?;

        let items: Vec<_> = items
            .iter()
            .map(|(id, text)| Ok((*id, wide(text)?)))
            .collect::<Result<_, String>>()?;

        unsafe {
            let mut point: POINT = zeroed();

            if GetCursorPos(&mut point) == 0 {
                return Err("Cannot read cursor position".into());
            }

            let popup = CreatePopupMenu();

            if popup.is_null() {
                return Err("Cannot create popup menu".into());
            }

            for (id, text) in &items {
                if AppendMenuW(popup, MF_STRING, *id as usize, text.as_ptr()) == 0 {
                    DestroyMenu(popup);

                    return Err("Cannot add popup menu item".into());
                }
            }

            let result = TrackPopupMenu(
                popup,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                hwnd,
                null(),
            );

            DestroyMenu(popup);

            Ok(result)
        }
    }

    // 기존 Bitmap 해제
    fn clear_bitmap(&mut self, id: u16, hwnd: windows_sys::Win32::Foundation::HWND) {
        let returned =
            (unsafe { SendMessageW(hwnd, STM_SETIMAGE, IMAGE_BITMAP as usize, 0) }) as HANDLE;

        let old = self.extra_controls.images.remove(&id);

        if !returned.is_null()
            && old
                .as_ref()
                .is_none_or(|img| returned != img.loaded && returned != img.displayed)
        {
            unsafe {
                DeleteObject(returned);
            }
        }

        drop(old);
    }

    // BMP 이미지 불러오기
    pub(crate) fn image_load(&mut self, id: u16, path: &str) -> Result<(), String> {
        let hwnd = self.extra_control(id, ControlKind::ImageBox)?.hwnd;

        if !path.to_ascii_lowercase().ends_with(".bmp") {
            return Err("Only BMP images are supported".into());
        }

        let path = wide(path)?;

        let loaded = unsafe {
            LoadImageW(
                null_mut(),
                path.as_ptr(),
                IMAGE_BITMAP,
                0,
                0,
                LR_LOADFROMFILE,
            )
        };

        if loaded.is_null() {
            return Err("Cannot load BMP image".into());
        }

        self.clear_bitmap(id, hwnd);

        unsafe {
            SendMessageW(hwnd, STM_SETIMAGE, IMAGE_BITMAP as usize, loaded as isize);
        }

        let displayed =
            (unsafe { SendMessageW(hwnd, STM_GETIMAGE, IMAGE_BITMAP as usize, 0) }) as HANDLE;

        if displayed.is_null() {
            unsafe {
                DeleteObject(loaded);
            }

            return Err("Cannot display BMP image".into());
        }

        self.extra_controls
            .images
            .insert(id, ImageHandles { loaded, displayed });

        Ok(())
    }

    pub(crate) fn image_clear(&mut self, id: u16) -> Result<(), String> {
        let hwnd = self.extra_control(id, ControlKind::ImageBox)?.hwnd;

        self.clear_bitmap(id, hwnd);

        Ok(())
    }

    // Form 활성화 상태
    pub(crate) fn form_enabled(&mut self) -> Result<bool, String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        let hwnd = self.hwnd.ok_or("Missing window")?;

        Ok((unsafe { IsWindowEnabled(hwnd) }) != 0)
    }

    // Form 입력 활성화/비활성화
    pub(crate) fn set_form_enabled(&mut self, enabled: bool) -> Result<(), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        let hwnd = self.hwnd.ok_or("Missing window")?;

        unsafe {
            EnableWindow(hwnd, if enabled { 1 } else { 0 });
        }

        Ok(())
    }

    pub(super) fn forget_extra_control(&mut self, id: u16) {
        self.extra_controls.images.remove(&id);

        self.extra_controls
            .toolbar_buttons
            .retain(|_, owner| *owner != id);
    }
}
