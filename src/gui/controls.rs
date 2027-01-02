use super::native::GuiRuntime;

use std::{ io, ptr::null };

use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{ GetStockObject, DEFAULT_GUI_FONT },
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

use windows_sys::Win32::System::SystemServices::{ SS_BITMAP, SS_CENTERIMAGE };

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ControlKind {
    Label,
    Button,
    TextBox,
    CheckBox,
    ComboBox,
    ListBox,

    RadioButton,
    ProgressBar,
    GroupBox,

    DataGrid,
    TreeView,
    TabControl,

    ToolBar,
    StatusBar,
    DatePicker,
    ImageBox,
    MultiLineTextBox,
    PasswordBox,
}

impl ControlKind {
    fn parse(name: &str) -> Result<Self, String> {
        match name.to_ascii_uppercase().as_str() {
            "LABEL" => Ok(Self::Label),
            "BUTTON" => Ok(Self::Button),
            "TEXTBOX" => Ok(Self::TextBox),
            "CHECKBOX" => Ok(Self::CheckBox),
            "COMBOBOX" => Ok(Self::ComboBox),
            "LISTBOX" => Ok(Self::ListBox),
            "RADIOBUTTON" => Ok(Self::RadioButton),
            "PROGRESSBAR" => Ok(Self::ProgressBar),
            "GROUPBOX" => Ok(Self::GroupBox),
            "DATAGRID" => Ok(Self::DataGrid),
            "TREEVIEW" => Ok(Self::TreeView),
            "TABCONTROL" => Ok(Self::TabControl),

            "TOOLBAR" => Ok(Self::ToolBar),
            "STATUSBAR" => Ok(Self::StatusBar),
            "DATEPICKER" => Ok(Self::DatePicker),
            "IMAGEBOX" => Ok(Self::ImageBox),
            "MULTILINETEXTBOX" => Ok(Self::MultiLineTextBox),
            "PASSWORDBOX" => Ok(Self::PasswordBox),

            _ => Err(format!("Unknown control type: {name}")),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Control {
    pub(super) hwnd: HWND,
    pub(super) kind: ControlKind,
}

fn wide(text: &str) -> Result<Vec<u16>, String> {
    if text.contains('\0') {
        return Err("Invalid control text".into());
    }

    Ok(text.encode_utf16().chain(std::iter::once(0)).collect())
}

fn os_error() -> String {
    io::Error::last_os_error().to_string()
}

impl GuiRuntime {
    pub(crate) fn add_control(
        &mut self,
        kind: &str,
        id: u16,
        text: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32
    ) -> Result<(), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        if self.controls.contains_key(&id) {
            return Err(format!("Duplicate control ID: {id}"));
        }

        let parent = self.hwnd.ok_or("Missing parent window")?;

        let kind = ControlKind::parse(kind)?;

        let base = WS_CHILD | WS_VISIBLE;

        let (class, style) = match kind {
            ControlKind::Label => ("STATIC", base),

            ControlKind::Button => ("BUTTON", base | (BS_PUSHBUTTON as u32)),

            ControlKind::TextBox => ("EDIT", base | WS_BORDER | (ES_AUTOHSCROLL as u32)),

            ControlKind::CheckBox => ("BUTTON", base | (BS_AUTOCHECKBOX as u32)),

            ControlKind::ComboBox => ("COMBOBOX", base | WS_VSCROLL | (CBS_DROPDOWNLIST as u32)),

            ControlKind::ListBox =>
                ("LISTBOX", base | WS_BORDER | WS_VSCROLL | (LBS_NOTIFY as u32)),

            ControlKind::RadioButton => {
                let first_radio = !self.controls
                    .values()
                    .any(|control| control.kind == ControlKind::RadioButton);

                let group_style = if first_radio { WS_GROUP | WS_TABSTOP } else { 0 };

                ("BUTTON", base | (BS_AUTORADIOBUTTON as u32) | group_style)
            }

            ControlKind::ProgressBar => {
                super::extended::init_progress()?;

                ("msctls_progress32", base)
            }

            ControlKind::GroupBox => ("BUTTON", base | (BS_GROUPBOX as u32)),

            ControlKind::DataGrid => {
                super::advanced::init_advanced()?;

                (
                    "SysListView32",
                    base |
                        WS_BORDER |
                        WS_CLIPSIBLINGS |
                        (windows_sys::Win32::UI::Controls::LVS_REPORT as u32) |
                        (windows_sys::Win32::UI::Controls::LVS_SINGLESEL as u32),
                )
            }

            ControlKind::TreeView => {
                super::advanced::init_advanced()?;

                (
                    "SysTreeView32",
                    base |
                        WS_BORDER |
                        (windows_sys::Win32::UI::Controls::TVS_HASLINES as u32) |
                        (windows_sys::Win32::UI::Controls::TVS_HASBUTTONS as u32) |
                        (windows_sys::Win32::UI::Controls::TVS_LINESATROOT as u32),
                )
            }

            ControlKind::TabControl => {
                super::advanced::init_advanced()?;

                ("SysTabControl32", base | WS_CLIPSIBLINGS)
            }

            ControlKind::ToolBar => {
                use windows_sys::Win32::UI::Controls::*;

                super::extra_controls::init_extra_controls()?;

                (
                    "ToolbarWindow32",
                    base |
                        (CCS_NORESIZE as u32) |
                        (CCS_NOPARENTALIGN as u32) |
                        (TBSTYLE_FLAT as u32) |
                        (TBSTYLE_LIST as u32),
                )
            }

            ControlKind::StatusBar => {
                use windows_sys::Win32::UI::Controls::*;

                super::extra_controls::init_extra_controls()?;

                ("msctls_statusbar32", base | (CCS_NORESIZE as u32) | (CCS_NOPARENTALIGN as u32))
            }

            ControlKind::DatePicker => {
                super::extra_controls::init_extra_controls()?;

                ("SysDateTimePick32", base | WS_TABSTOP)
            }

            ControlKind::ImageBox => {
                ("STATIC", base | (SS_BITMAP as u32) | (SS_CENTERIMAGE as u32))
            }

            ControlKind::MultiLineTextBox => {
                (
                    "EDIT",
                    base |
                        WS_BORDER |
                        WS_VSCROLL |
                        WS_TABSTOP |
                        (ES_MULTILINE as u32) |
                        (ES_AUTOVSCROLL as u32) |
                        (ES_WANTRETURN as u32),
                )
            }

            ControlKind::PasswordBox => {
                (
                    "EDIT",
                    base | WS_BORDER | WS_TABSTOP | (ES_PASSWORD as u32) | (ES_AUTOHSCROLL as u32),
                )
            }
        };

        let class = wide(class)?;

        let caption = if matches!(kind, ControlKind::ComboBox | ControlKind::ListBox) {
            wide("")?
        } else {
            wide(text)?
        };

        unsafe {
            let instance = GetModuleHandleW(null());

            if instance.is_null() {
                return Err(os_error());
            }

            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                caption.as_ptr(),
                style,
                x,
                y,
                width,
                height,
                parent,
                id as usize as _,
                instance,
                null()
            );

            if hwnd.is_null() {
                return Err(os_error());
            }

            if kind == ControlKind::DataGrid {
                use windows_sys::Win32::UI::Controls::{
                    LVM_SETEXTENDEDLISTVIEWSTYLE,
                    LVS_EX_FULLROWSELECT,
                    LVS_EX_GRIDLINES,
                };

                SendMessageW(
                    hwnd,
                    LVM_SETEXTENDEDLISTVIEWSTYLE,
                    0,
                    (LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES) as isize
                );
            }

            if kind == ControlKind::StatusBar {
                use windows_sys::Win32::UI::Controls::SB_SETPARTS;

                let edge = -1i32;

                SendMessageW(hwnd, SB_SETPARTS, 1, &edge as *const _ as isize);
            }

            if kind == ControlKind::ToolBar {
                use windows_sys::Win32::UI::Controls::{
                    TB_SETMAXTEXTROWS,
                    TB_BUTTONSTRUCTSIZE,
                    TBBUTTON,
                };

                SendMessageW(hwnd, TB_BUTTONSTRUCTSIZE, std::mem::size_of::<TBBUTTON>(), 0);
                SendMessageW(hwnd, TB_SETMAXTEXTROWS, 1, 0);
            }

            // Windows 기본 GUI 폰트 적용
            let font = GetStockObject(DEFAULT_GUI_FONT);

            if !font.is_null() {
                SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
            }

            self.controls.insert(id, Control { hwnd, kind });
        }

        Ok(())
    }

    pub(super) fn get_control(&mut self, id: u16) -> Result<Control, String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        let control = self.controls
            .get(&id)
            .copied()
            .ok_or_else(|| format!("Unknown control ID: {id}"))?;

        if (unsafe { IsWindow(control.hwnd) }) == 0 {
            self.controls.remove(&id);

            return Err("Control has been destroyed".into());
        }

        Ok(control)
    }

    // Label, Button, TextBox, CheckBox
    fn text_control(&mut self, id: u16) -> Result<Control, String> {
        let control = self.get_control(id)?;

        match control.kind {
            | ControlKind::Label
            | ControlKind::Button
            | ControlKind::TextBox
            | ControlKind::MultiLineTextBox
            | ControlKind::PasswordBox
            | ControlKind::CheckBox
            | ControlKind::RadioButton
            | ControlKind::GroupBox => Ok(control),

            _ => Err("Control does not support text".into()),
        }
    }

    pub(crate) fn set_text(&mut self, id: u16, text: &str) -> Result<(), String> {
        let control = self.text_control(id)?;

        let text = wide(text)?;

        let result = unsafe { SetWindowTextW(control.hwnd, text.as_ptr()) };

        if result == 0 {
            return Err(os_error());
        }

        Ok(())
    }

    pub(crate) fn get_text(&mut self, id: u16) -> Result<String, String> {
        let control = self.text_control(id)?;

        unsafe {
            let length = GetWindowTextLengthW(control.hwnd);

            if !(0..=1_000_000).contains(&length) {
                return Err("Invalid control text length".into());
            }

            let mut buffer = vec![0u16; length as usize + 1];

            let copied = GetWindowTextW(control.hwnd, buffer.as_mut_ptr(), buffer.len() as i32);

            Ok(String::from_utf16_lossy(&buffer[..copied.max(0) as usize]))
        }
    }

    // CheckBox
    pub(crate) fn set_checked(&mut self, id: u16, checked: bool) -> Result<(), String> {
        let control = self.get_control(id)?;

        match control.kind {
            ControlKind::CheckBox => unsafe {
                SendMessageW(control.hwnd, BM_SETCHECK, if checked { 1 } else { 0 }, 0);
            }

            ControlKind::RadioButton => {
                if checked {
                    for (&other_id, other) in &self.controls {
                        if other.kind == ControlKind::RadioButton {
                            unsafe {
                                SendMessageW(
                                    other.hwnd,
                                    BM_SETCHECK,
                                    if other_id == id {
                                        1
                                    } else {
                                        0
                                    },
                                    0
                                );
                            }
                        }
                    }
                } else {
                    unsafe {
                        SendMessageW(control.hwnd, BM_SETCHECK, 0, 0);
                    }
                }
            }

            _ => {
                return Err("Control must be CheckBox or RadioButton".into());
            }
        }

        Ok(())
    }

    pub(crate) fn is_checked(&mut self, id: u16) -> Result<bool, String> {
        let control = self.get_control(id)?;

        if !matches!(control.kind, ControlKind::CheckBox | ControlKind::RadioButton) {
            return Err("Control must be CheckBox or RadioButton".into());
        }

        let state = unsafe { SendMessageW(control.hwnd, BM_GETCHECK, 0, 0) };

        Ok(state == 1)
    }

    // ComboBox / ListBox
    pub(crate) fn add_item(&mut self, id: u16, text: &str) -> Result<(), String> {
        let control = self.get_control(id)?;

        let message = match control.kind {
            ControlKind::ComboBox => CB_ADDSTRING,
            ControlKind::ListBox => LB_ADDSTRING,

            _ => {
                return Err("Control must be ComboBox or ListBox".into());
            }
        };

        let text = wide(text)?;

        let result = unsafe { SendMessageW(control.hwnd, message, 0, text.as_ptr() as isize) };

        if result < 0 {
            return Err("Cannot add control item".into());
        }

        Ok(())
    }

    pub(crate) fn select_item(&mut self, id: u16, index: i32) -> Result<(), String> {
        let control = self.get_control(id)?;

        let (select_message, count_message) = match control.kind {
            ControlKind::ComboBox => (CB_SETCURSEL, CB_GETCOUNT),

            ControlKind::ListBox => (LB_SETCURSEL, LB_GETCOUNT),

            _ => {
                return Err("Control must be ComboBox or ListBox".into());
            }
        };

        unsafe {
            let count = SendMessageW(control.hwnd, count_message, 0, 0);

            if count < 0 || index < -1 || (index >= 0 && (index as isize) >= count) {
                return Err("Selection index out of range".into());
            }

            let result = SendMessageW(control.hwnd, select_message, index as usize, 0);

            if index != -1 && result < 0 {
                return Err("Cannot select control item".into());
            }
        }

        Ok(())
    }

    pub(crate) fn selected_index(&mut self, id: u16) -> Result<i32, String> {
        let control = self.get_control(id)?;

        let message = match control.kind {
            ControlKind::ComboBox => CB_GETCURSEL,

            ControlKind::ListBox => LB_GETCURSEL,

            _ => {
                return Err("Control must be ComboBox or ListBox".into());
            }
        };

        let index = unsafe { SendMessageW(control.hwnd, message, 0, 0) };

        Ok(index as i32)
    }
}
