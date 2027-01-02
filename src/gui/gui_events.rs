use super::{controls::ControlKind, native::GuiRuntime};

use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    rc::{Rc, Weak},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::{
        Controls::{
            LVIF_STATE, LVIS_SELECTED, LVN_ITEMCHANGED, NMHDR, NMLISTVIEW, TCN_SELCHANGE,
            TVN_SELCHANGEDA, TVN_SELCHANGEDW,
        },
        WindowsAndMessaging::*,
    },
};

use super::designer::InputData;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum GuiEventKind {
    Click,
    TextChanged,
    CheckedChanged,
    SelectionChanged,
    FormClosed,
    MenuClick,
    Tick,
    FormResized,
    ToolbarClick,
    DateChanged,
    ContextMenu,
    ValueChanged,
    MouseDown,
    MouseUp,
    MouseMove,
    DoubleClick,
    KeyDown,
    KeyUp,
}

impl GuiEventKind {
    pub(crate) fn parse(name: &str) -> Result<Self, String> {
        match name.to_ascii_uppercase().as_str() {
            "CLICK" => Ok(Self::Click),
            "TEXTCHANGED" => Ok(Self::TextChanged),
            "CHECKEDCHANGED" => Ok(Self::CheckedChanged),
            "SELECTIONCHANGED" => Ok(Self::SelectionChanged),
            "FORMCLOSED" => Ok(Self::FormClosed),
            "MENUCLICK" => Ok(Self::MenuClick),
            "TICK" => Ok(Self::Tick),
            "FORMRESIZED" => Ok(Self::FormResized),
            "MOUSEDOWN" => Ok(Self::MouseDown),
            "MOUSEUP" => Ok(Self::MouseUp),
            "MOUSEMOVE" => Ok(Self::MouseMove),
            "DOUBLECLICK" => Ok(Self::DoubleClick),
            "KEYDOWN" => Ok(Self::KeyDown),
            "KEYUP" => Ok(Self::KeyUp),

            "TOOLBARCLICK" => Ok(Self::ToolbarClick),
            "DATECHANGED" => Ok(Self::DateChanged),
            "CONTEXTMENU" => Ok(Self::ContextMenu),
            "VALUECHANGED" => Ok(Self::ValueChanged),
            _ => Err(format!("Unknown GUI event: {name}")),
        }
    }
}

enum RawEvent {
    Command {
        id: u16,
        notification: u16,
        child: HWND,
    },

    Menu(u16),

    Timer(u16),

    Closed,
    Resized,

    Notify {
        id: u16,
        code: u32,
        child: HWND,
    },

    Context(HWND),

    Scroll {
        child: HWND,
        request: u16,
        track: i32,
    },

    Input {
        child: HWND,
        event: GuiEventKind,
        data: InputData,
    },
}

#[derive(Default)]
pub(super) struct QueueState {
    pending: VecDeque<RawEvent>,
    accepting_commands: bool,
    destroyed: bool,
    last_input: Option<InputData>,
}

pub(super) type EventQueue = Rc<RefCell<QueueState>>;

thread_local! {
    static WINDOWS: RefCell<HashMap<HWND, Weak<RefCell<QueueState>>>> = RefCell::new(
        HashMap::new()
    );
}

pub(super) struct CaptureGuard {
    queue: EventQueue,
    previous: bool,
}

pub(super) fn capture(queue: &EventQueue) -> CaptureGuard {
    let previous = queue.borrow().accepting_commands;

    queue.borrow_mut().accepting_commands = true;

    CaptureGuard {
        queue: Rc::clone(queue),
        previous,
    }
}

impl Drop for CaptureGuard {
    fn drop(&mut self) {
        self.queue.borrow_mut().accepting_commands = self.previous;
    }
}

// Windows Window Procedure에서 호출
pub(super) fn record_message(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) {
    if message != WM_COMMAND
        && message != WM_DESTROY
        && message != WM_TIMER
        && message != WM_NOTIFY
        && message != WM_CONTEXTMENU
        && message != WM_HSCROLL
        && message != WM_VSCROLL
    {
        return;
    }

    let _ = WINDOWS.try_with(|windows| {
        let Ok(mut windows) = windows.try_borrow_mut() else {
            return;
        };

        let queue = windows.get(&hwnd).and_then(Weak::upgrade);

        if message == WM_DESTROY {
            windows.remove(&hwnd);
        }

        let Some(queue) = queue else {
            return;
        };

        let Ok(mut state) = queue.try_borrow_mut() else {
            return;
        };

        // 창 종료
        if message == WM_DESTROY {
            state.destroyed = true;
            state.pending.clear();
            state.pending.push_back(RawEvent::Closed);

            return;
        }

        if !state.accepting_commands {
            return;
        }

        let raw = if message == WM_HSCROLL || message == WM_VSCROLL {
            if lparam == 0 {
                return;
            }
            RawEvent::Scroll {
                child: lparam as HWND,
                request: (wparam & 0xffff) as u16,
                track: ((wparam >> 16) & 0xffff) as i32,
            }
        } else if message == WM_CONTEXTMENU {
            RawEvent::Context(wparam as HWND)
        } else if message == WM_NOTIFY {
            if lparam == 0 {
                return;
            }

            let header = unsafe { &*(lparam as *const NMHDR) };

            let Ok(id) = u16::try_from(header.idFrom) else {
                return;
            };

            let code = header.code as u32;

            // DataGrid에서는 실제 선택 상태 변경만 처리
            if code == (LVN_ITEMCHANGED as u32) {
                let notification = unsafe { &*(lparam as *const NMLISTVIEW) };

                if (notification.uChanged & (LVIF_STATE as u32)) == 0 {
                    return;
                }

                if ((notification.uOldState ^ notification.uNewState) & (LVIS_SELECTED as u32)) == 0
                {
                    return;
                }
            }

            RawEvent::Notify {
                id,
                code,
                child: header.hwndFrom,
            }
        } else if message == WM_TIMER {
            let Ok(id) = u16::try_from(wparam) else {
                return;
            };

            RawEvent::Timer(id)
        } else {
            let id = (wparam & 0xffff) as u16;

            let notification = ((wparam >> 16) & 0xffff) as u16;

            if lparam == 0 {
                // 일반 메뉴 명령만 처리
                if notification != 0 {
                    return;
                }

                RawEvent::Menu(id)
            } else {
                RawEvent::Command {
                    id,
                    notification,
                    child: lparam as HWND,
                }
            }
        };

        if state.pending.len() >= 1024 {
            state.pending.pop_front();
        }

        state.pending.push_back(raw);
    });
}

impl GuiRuntime {
    pub(super) fn attach_events(&mut self, hwnd: HWND) {
        // 새 창에는 독립적인 이벤트 큐 사용
        self.events = EventQueue::default();

        WINDOWS.with(|windows| {
            windows
                .borrow_mut()
                .insert(hwnd, Rc::downgrade(&self.events));
        });
    }

    pub(crate) fn validate_gui_event(
        &mut self,
        id: u16,
        event: GuiEventKind,
    ) -> Result<(), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        if matches!(
            event,
            GuiEventKind::MouseDown
                | GuiEventKind::MouseUp
                | GuiEventKind::MouseMove
                | GuiEventKind::DoubleClick
                | GuiEventKind::KeyDown
                | GuiEventKind::KeyUp
        ) {
            if id != 0 {
                self.get_control(id)?;
            }

            return Ok(());
        }

        // 0번은 Form 자체의 이벤트
        if id == 0 {
            return if matches!(
                event,
                GuiEventKind::FormClosed | GuiEventKind::FormResized | GuiEventKind::ContextMenu
            ) {
                Ok(())
            } else {
                Err("Invalid Form event".into())
            };
        }

        match event {
            GuiEventKind::ToolbarClick => {
                if let Some(&toolbar) = self.extra_controls.toolbar_buttons.get(&id) {
                    self.get_control(toolbar)?;

                    return Ok(());
                }

                return Err("Unknown toolbar command ID".into());
            }
            GuiEventKind::ContextMenu => {
                self.get_control(id)?;

                return Ok(());
            }
            GuiEventKind::MenuClick => {
                if self.extra.menu_ids.contains(&id) {
                    return Ok(());
                }

                return Err("Unknown menu ID".into());
            }
            GuiEventKind::Tick => {
                if self.extra.timers.contains(&id) {
                    return Ok(());
                }

                return Err("Unknown timer ID".into());
            }
            _ => {}
        }

        let control = self.get_control(id)?;

        let valid = matches!(
            (control.kind, event),
            (ControlKind::Button, GuiEventKind::Click) |
                (ControlKind::TextBox, GuiEventKind::TextChanged) |
                (ControlKind::CheckBox, GuiEventKind::CheckedChanged) |
                (ControlKind::ComboBox, GuiEventKind::SelectionChanged) |
                (ControlKind::ListBox, GuiEventKind::SelectionChanged) |
                (ControlKind::RadioButton, GuiEventKind::CheckedChanged) |
                (ControlKind::DataGrid, GuiEventKind::SelectionChanged) |
                (ControlKind::TreeView, GuiEventKind::SelectionChanged) |
                (ControlKind::TabControl, GuiEventKind::SelectionChanged) |
                (ControlKind::MultiLineTextBox, GuiEventKind::TextChanged) |
                (ControlKind::PasswordBox, GuiEventKind::TextChanged) |
                (ControlKind::DatePicker, GuiEventKind::DateChanged) |
                // 신규 이벤트
                (ControlKind::RichTextBox | ControlKind::CodeEditor, GuiEventKind::TextChanged) |
                (ControlKind::HScrollBar, GuiEventKind::ValueChanged) |
                (ControlKind::VScrollBar, GuiEventKind::ValueChanged)
        );

        if !valid {
            return Err("Unsupported event for control".into());
        }

        Ok(())
    }

    pub(crate) fn next_gui_event(&mut self) -> Option<(u16, GuiEventKind)> {
        loop {
            let raw = {
                let mut queue = self.events.borrow_mut();
                let raw = queue.pending.pop_front()?;
                queue.last_input = None;
                raw
            };

            match raw {
                RawEvent::Closed => {
                    return Some((0, GuiEventKind::FormClosed));
                }

                RawEvent::Command {
                    id,
                    notification,
                    child,
                } => {
                    if notification == (BN_CLICKED as u16) {
                        if let Some(toolbar) = self.extra_controls.toolbar_buttons.get(&id) {
                            if self.controls.get(toolbar).is_some_and(|c| c.hwnd == child) {
                                return Some((id, GuiEventKind::ToolbarClick));
                            }
                        }
                    }

                    let Some(control) = self.controls.get(&id) else {
                        continue;
                    };

                    // 다른 컨트롤 메시지 제외
                    if control.hwnd != child {
                        continue;
                    }

                    let event = match control.kind {
                        ControlKind::Button if notification == (BN_CLICKED as u16) => {
                            GuiEventKind::Click
                        }

                        ControlKind::TextBox
                        | ControlKind::RichTextBox
                        | ControlKind::CodeEditor
                        | ControlKind::MultiLineTextBox
                        | ControlKind::PasswordBox
                            if notification == (EN_CHANGE as u16) =>
                        {
                            GuiEventKind::TextChanged
                        }

                        ControlKind::CheckBox if notification == (BN_CLICKED as u16) => {
                            GuiEventKind::CheckedChanged
                        }

                        ControlKind::ComboBox if notification == (CBN_SELCHANGE as u16) => {
                            GuiEventKind::SelectionChanged
                        }

                        ControlKind::ListBox if notification == (LBN_SELCHANGE as u16) => {
                            GuiEventKind::SelectionChanged
                        }

                        ControlKind::RadioButton if notification == (BN_CLICKED as u16) => {
                            GuiEventKind::CheckedChanged
                        }

                        _ => {
                            continue;
                        }
                    };

                    return Some((id, event));
                }

                RawEvent::Menu(id) => {
                    if self.extra_controls.toolbar_buttons.contains_key(&id) {
                        return Some((id, GuiEventKind::ToolbarClick));
                    }

                    if self.extra.menu_ids.contains(&id) {
                        return Some((id, GuiEventKind::MenuClick));
                    }
                }

                RawEvent::Timer(id) => {
                    if self.extra.timers.contains(&id) {
                        return Some((id, GuiEventKind::Tick));
                    }
                }

                RawEvent::Notify { id, code, child } => {
                    let Some(control) = self.controls.get(&id).copied() else {
                        continue;
                    };

                    if control.hwnd != child {
                        continue;
                    }

                    if control.kind == ControlKind::DatePicker
                        && code == (windows_sys::Win32::UI::Controls::DTN_DATETIMECHANGE as u32)
                    {
                        return Some((id, GuiEventKind::DateChanged));
                    }

                    let valid = match control.kind {
                        ControlKind::DataGrid => code == (LVN_ITEMCHANGED as u32),

                        ControlKind::TreeView => {
                            code == (TVN_SELCHANGEDW as u32) || code == (TVN_SELCHANGEDA as u32)
                        }

                        ControlKind::TabControl => code == (TCN_SELCHANGE as u32),

                        _ => false,
                    };

                    if !valid {
                        continue;
                    }

                    if control.kind == ControlKind::TabControl {
                        // 해당 탭에 연결된 컴포넌트 표시
                        let _ = self.refresh_tab(id);
                    }

                    return Some((id, GuiEventKind::SelectionChanged));
                }

                RawEvent::Resized => {
                    return Some((0, GuiEventKind::FormResized));
                }

                RawEvent::Context(child) => {
                    if self.hwnd == Some(child) {
                        return Some((0, GuiEventKind::ContextMenu));
                    }

                    if let Some((&id, _)) = self.controls.iter().find(|(_, c)| c.hwnd == child) {
                        return Some((id, GuiEventKind::ContextMenu));
                    }
                }

                RawEvent::Scroll {
                    child,
                    request,
                    track,
                } => {
                    if let Some(id) = self.handle_scroll(child, request, track) {
                        return Some((id, GuiEventKind::ValueChanged));
                    }
                }

                RawEvent::Input { child, event, data } => {
                    let id = if self.hwnd == Some(child) {
                        0
                    } else {
                        let Some(id) = self
                            .controls
                            .iter()
                            .find(|(_, c)| c.hwnd == child)
                            .map(|(&id, _)| id)
                        else {
                            continue;
                        };
                        id
                    };
                    self.handle_splitter_input(id, event, data);
                    self.events.borrow_mut().last_input = Some(data);
                    return Some((id, event));
                }
            }
        }
    }

    pub(super) fn window_destroyed(&self) -> bool {
        self.events.borrow().destroyed
    }

    pub(crate) fn has_pending_gui_events(&self) -> bool {
        !self.events.borrow().pending.is_empty()
    }

    pub(super) fn queue_form_resize(&self) {
        let mut queue = self.events.borrow_mut();

        if queue.destroyed {
            return;
        }

        // 같은 Resize 이벤트 중복 등록 방지
        if queue
            .pending
            .iter()
            .any(|event| matches!(event, RawEvent::Resized))
        {
            return;
        }

        if queue.pending.len() >= 1024 {
            queue.pending.pop_front();
        }

        queue.pending.push_back(RawEvent::Resized);
    }

    pub(super) fn forget_control_events(&self, handles: &[HWND], commands: &[u16]) {
        self.events
            .borrow_mut()
            .pending
            .retain(|event| match event {
                RawEvent::Input { child, .. }
                | RawEvent::Command { child, .. }
                | RawEvent::Notify { child, .. }
                | RawEvent::Scroll { child, .. }
                | RawEvent::Context(child) => !handles.contains(child),

                RawEvent::Menu(id) => !commands.contains(id),

                _ => true,
            });
    }

    pub(crate) fn event_input(&self) -> Result<InputData, String> {
        self.events
            .borrow()
            .last_input
            .ok_or("No mouse or keyboard event".into())
    }

    pub(super) fn capture_input(&self, msg: &MSG) -> bool {
        let child = msg.hwnd;

        if self.hwnd != Some(child) && !self.controls.values().any(|c| c.hwnd == child) {
            return false;
        }

        let (event, button) = match msg.message {
            WM_LBUTTONDOWN => (GuiEventKind::MouseDown, 1),
            WM_RBUTTONDOWN => (GuiEventKind::MouseDown, 2),
            WM_MBUTTONDOWN => (GuiEventKind::MouseDown, 3),
            WM_LBUTTONUP => (GuiEventKind::MouseUp, 1),
            WM_RBUTTONUP => (GuiEventKind::MouseUp, 2),
            WM_MBUTTONUP => (GuiEventKind::MouseUp, 3),
            WM_LBUTTONDBLCLK => (GuiEventKind::DoubleClick, 1),
            WM_RBUTTONDBLCLK => (GuiEventKind::DoubleClick, 2),
            WM_MBUTTONDBLCLK => (GuiEventKind::DoubleClick, 3),
            WM_MOUSEMOVE => (GuiEventKind::MouseMove, 0),
            WM_KEYDOWN | WM_SYSKEYDOWN => (GuiEventKind::KeyDown, 0),
            WM_KEYUP | WM_SYSKEYUP => (GuiEventKind::KeyUp, 0),

            _ => {
                return true;
            }
        };

        let key = matches!(event, GuiEventKind::KeyDown | GuiEventKind::KeyUp);

        let data = InputData {
            x: if key {
                0
            } else {
                msg.lParam as u16 as i16 as i32
            },

            y: if key {
                0
            } else {
                ((msg.lParam as usize) >> 16) as u16 as i16 as i32
            },

            screen_x: msg.pt.x,
            screen_y: msg.pt.y,

            button,

            buttons: if key { 0 } else { (msg.wParam & 0x0013) as i32 },

            key: if key { msg.wParam as i32 } else { 0 },
        };

        let mut queue = self.events.borrow_mut();

        if queue.destroyed || !queue.accepting_commands {
            return true;
        }

        // 연속 MouseMove 메시지 병합
        if event == GuiEventKind::MouseMove
            && matches!(
                queue.pending.back(),

                Some(RawEvent::Input {
                    child: previous,
                    event: GuiEventKind::MouseMove,
                    ..
                }) if *previous == child
            )
        {
            queue.pending.pop_back();
        }

        if queue.pending.len() >= 1024 {
            queue.pending.pop_front();
        }

        queue
            .pending
            .push_back(RawEvent::Input { child, event, data });

        true
    }
}
