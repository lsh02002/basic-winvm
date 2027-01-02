use super::{ native::GuiRuntime, controls::ControlKind };

use std::{ cell::RefCell, collections::{ HashMap, VecDeque }, rc::{ Rc, Weak } };

use windows_sys::Win32::{ Foundation::{ HWND, LPARAM, WPARAM }, UI::WindowsAndMessaging::* };

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum GuiEventKind {
    Click,
    TextChanged,
    CheckedChanged,
    SelectionChanged,
    FormClosed,
}

impl GuiEventKind {
    pub(crate) fn parse(name: &str) -> Result<Self, String> {
        match name.to_ascii_uppercase().as_str() {
            "CLICK" => { Ok(Self::Click) }

            "TEXTCHANGED" => { Ok(Self::TextChanged) }

            "CHECKEDCHANGED" => { Ok(Self::CheckedChanged) }

            "SELECTIONCHANGED" => { Ok(Self::SelectionChanged) }

            "FORMCLOSED" => { Ok(Self::FormClosed) }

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

    Closed,
}

#[derive(Default)]
pub(super) struct QueueState {
    pending: VecDeque<RawEvent>,
    accepting_commands: bool,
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
    if message != WM_COMMAND && message != WM_DESTROY {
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

        // 창 종료 이벤트
        if message == WM_DESTROY {
            state.pending.clear();

            state.pending.push_back(RawEvent::Closed);

            return;
        }

        // 메뉴 명령 등은 제외
        if lparam == 0 {
            return;
        }

        // 초기화 및 프로그램에 의한
        // 상태 변경 알림은 제외
        if !state.accepting_commands {
            return;
        }

        let id = (wparam & 0xffff) as u16;

        let notification = ((wparam >> 16) & 0xffff) as u16;

        let child = lparam as HWND;

        // 이벤트 큐 크기 제한
        if state.pending.len() >= 1024 {
            state.pending.pop_front();
        }

        state.pending.push_back(RawEvent::Command {
            id,
            notification,
            child,
        });
    });
}

impl GuiRuntime {
    pub(super) fn attach_events(&mut self, hwnd: HWND) {
        // 새 창에는 독립적인 이벤트 큐 사용
        self.events = EventQueue::default();

        WINDOWS.with(|windows| {
            windows.borrow_mut().insert(hwnd, Rc::downgrade(&self.events));
        });
    }

    pub(crate) fn validate_gui_event(
        &mut self,
        id: u16,
        event: GuiEventKind
    ) -> Result<(), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        // 0번은 Form 자체의 이벤트
        if id == 0 {
            return if event == GuiEventKind::FormClosed {
                Ok(())
            } else {
                Err("Invalid Form event".into())
            };
        }

        let control = self.get_control(id)?;

        let valid = matches!(
            (control.kind, event),

            (ControlKind::Button, GuiEventKind::Click) |
                (ControlKind::TextBox, GuiEventKind::TextChanged) |
                (ControlKind::CheckBox, GuiEventKind::CheckedChanged) |
                (ControlKind::ComboBox, GuiEventKind::SelectionChanged) |
                (ControlKind::ListBox, GuiEventKind::SelectionChanged)
        );

        if !valid {
            return Err("Unsupported event for control".into());
        }

        Ok(())
    }

    pub(crate) fn next_gui_event(&mut self) -> Option<(u16, GuiEventKind)> {
        loop {
            let raw = self.events.borrow_mut().pending.pop_front()?;

            match raw {
                RawEvent::Closed => {
                    return Some((0, GuiEventKind::FormClosed));
                }

                RawEvent::Command { id, notification, child } => {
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

                        ControlKind::TextBox if notification == (EN_CHANGE as u16) => {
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

                        _ => {
                            continue;
                        }
                    };

                    return Some((id, event));
                }
            }
        }
    }
}
