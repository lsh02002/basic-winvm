#[cfg(windows)]
mod studio_gutter;

#[cfg(windows)]
mod studio_intellisense;

#[cfg(windows)]
mod component_mount;

#[cfg(windows)]
mod studio_project;

#[cfg(windows)]
mod studio;

#[cfg(windows)]
mod designer;

#[cfg(windows)]
mod containers;

#[cfg(windows)]
mod extra_controls;

#[cfg(windows)]
mod layout;

#[cfg(windows)]
pub(crate) use layout::Bounds;

#[cfg(windows)]
mod advanced;

#[cfg(windows)]
mod file_dialog;

#[cfg(windows)]
mod extended;

#[cfg(windows)]
mod gui_events;

#[cfg(windows)]
pub(crate) use gui_events::GuiEventKind;

#[cfg(windows)]
mod controls;

#[cfg(windows)]
mod native {
    use std::{
        io,
        mem::zeroed,
        ptr::{null, null_mut},
        sync::OnceLock,
    };

    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{GetSysColorBrush, COLOR_WINDOW},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    };

    static WINDOW_CLASS: OnceLock<Result<(), String>> = OnceLock::new();

    const CLASS_NAME: &str = "BasicWinVmWindow";

    #[derive(Default)]
    pub(crate) struct GuiRuntime {
        pub(super) hwnd: Option<HWND>,
        pub(super) controls: std::collections::HashMap<u16, super::controls::Control>,
        pub(super) events: super::gui_events::EventQueue,
        pub(super) extra: super::extended::ExtraState,
        pub(super) advanced: super::advanced::AdvancedState,
        pub(super) layout: super::layout::LayoutState,
        pub(super) extra_controls: super::extra_controls::ExtraControls,
        pub(super) designer: super::designer::DesignerState,
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn os_error() -> String {
        io::Error::last_os_error().to_string()
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        super::gui_events::record_message(hwnd, message, wparam, lparam);

        unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
    }

    fn register_window_class() -> Result<(), String> {
        WINDOW_CLASS
            .get_or_init(|| unsafe {
                let instance = GetModuleHandleW(null());

                if instance.is_null() {
                    return Err(os_error());
                }

                let class_name = wide(CLASS_NAME);

                let mut wc: WNDCLASSW = zeroed();

                wc.hInstance = instance;
                wc.lpfnWndProc = Some(window_proc);
                wc.lpszClassName = class_name.as_ptr();

                wc.style = CS_DBLCLKS;

                wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);

                wc.hbrBackground = GetSysColorBrush(COLOR_WINDOW);

                if RegisterClassW(&wc) == 0 {
                    return Err(os_error());
                }

                Ok(())
            })
            .clone()
    }

    impl GuiRuntime {
        pub(crate) fn open(&mut self, title: &str, width: i32, height: i32) -> Result<(), String> {
            if self.is_open() {
                return Err("A GUI window is already open".into());
            }

            if title.contains('\0') {
                return Err("Invalid window title".into());
            }

            register_window_class()?;

            let class_name = wide(CLASS_NAME);
            let title = wide(title);

            unsafe {
                let instance = GetModuleHandleW(null());

                if instance.is_null() {
                    return Err(os_error());
                }

                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    WS_OVERLAPPEDWINDOW,
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    width,
                    height,
                    null_mut(),
                    null_mut(),
                    instance,
                    null(),
                );

                if hwnd.is_null() {
                    return Err(os_error());
                }

                self.hwnd = Some(hwnd);
                self.attach_events(hwnd);

                ShowWindow(hwnd, SW_SHOW);
            }

            let size = self.client_size()?;

            self.layout.last_size = Some(size);

            Ok(())
        }

        pub(crate) fn is_open(&mut self) -> bool {
            if let Some(hwnd) = self.hwnd {
                if !self.window_destroyed() && (unsafe { IsWindow(hwnd) }) != 0 {
                    return true;
                }
            }

            self.hwnd = None;
            self.controls.clear();
            self.extra = Default::default();
            self.advanced = Default::default();
            self.layout = Default::default();
            self.extra_controls = Default::default();
            self.designer = Default::default();

            false
        }

        pub(crate) fn close(&mut self) -> Result<(), String> {
            if self.is_open() {
                if let Some(hwnd) = self.hwnd {
                    if (unsafe { DestroyWindow(hwnd) }) == 0 {
                        return Err(os_error());
                    }
                }
            }

            self.hwnd = None;
            self.controls.clear();
            self.extra = Default::default();
            self.advanced = Default::default();
            self.layout = Default::default();
            self.extra_controls = Default::default();
            self.designer = Default::default();

            Ok(())
        }

        pub(crate) fn poll_windows<'a>(windows: impl Iterator<Item = &'a Self>) -> bool {
            let windows: Vec<_> = windows.collect();

            let _captures: Vec<_> = windows
                .iter()
                .map(|window| super::gui_events::capture(&window.events))
                .collect();

            for _ in 0..64 {
                let mut message: MSG = unsafe { zeroed() };

                let received = unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) };

                if received == 0 {
                    break;
                }

                if message.message == WM_QUIT {
                    return true;
                }

                // Mouse / Keyboard Event 수집
                for window in &windows {
                    if window.capture_input(&message) {
                        break;
                    }
                }

                unsafe {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }

            false
        }

        fn checked_window(&mut self) -> Result<HWND, String> {
            if !self.is_open() {
                return Err("GUI window is not open".into());
            }

            self.hwnd.ok_or_else(|| "GUI window is not open".into())
        }

        pub(crate) fn set_window_title(&mut self, title: &str) -> Result<(), String> {
            if title.contains('\0') {
                return Err("Invalid window title".into());
            }

            let hwnd = self.checked_window()?;
            let text = wide(title);

            if (unsafe { SetWindowTextW(hwnd, text.as_ptr()) }) == 0 {
                return Err(os_error());
            }

            Ok(())
        }

        pub(crate) fn move_window(&mut self, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
            let hwnd = self.checked_window()?;

            let result = unsafe {
                SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE)
            };

            if result == 0 {
                return Err(os_error());
            }

            Ok(())
        }

        pub(crate) fn set_window_visible(&mut self, visible: bool) -> Result<(), String> {
            let hwnd = self.checked_window()?;

            unsafe {
                ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
            }

            Ok(())
        }

        pub(crate) fn focus_window(&mut self) -> Result<bool, String> {
            let hwnd = self.checked_window()?;

            Ok((unsafe { SetForegroundWindow(hwnd) }) != 0)
        }
    }

    impl Drop for GuiRuntime {
        fn drop(&mut self) {
            let _ = self.close();
        }
    }
}

#[cfg(not(windows))]
mod native {
    #[derive(Default)]
    pub(crate) struct GuiRuntime;

    impl GuiRuntime {
        pub(crate) fn open(
            &mut self,
            _title: &str,
            _width: i32,
            _height: i32,
        ) -> Result<(), String> {
            Err("Windows GUI is only available on Windows".into())
        }

        pub(crate) fn is_open(&mut self) -> bool {
            false
        }

        pub(crate) fn close(&mut self) -> Result<(), String> {
            Ok(())
        }

        pub(crate) fn poll(&mut self) -> Result<(), String> {
            Ok(())
        }

        pub(crate) fn run(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
}

pub(crate) use native::GuiRuntime;
