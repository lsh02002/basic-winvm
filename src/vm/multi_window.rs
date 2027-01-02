use super::{Op, Vm, VmStatus};

#[cfg(windows)]
use super::Value;

#[cfg(windows)]
use crate::gui::{GuiEventKind, GuiRuntime};

#[cfg(windows)]
fn integer(n: f64, min: i32, max: i32) -> Result<i32, String> {
    if !n.is_finite() || n.fract() != 0.0 || n < (min as f64) || n > (max as f64) {
        return Err(format!("Expected integer from {min} to {max}"));
    }

    Ok(n as i32)
}

#[cfg(windows)]
fn window_id(n: f64) -> Result<u16, String> {
    Ok(integer(n, 0, 32767)? as u16)
}

impl Vm {
    // 모든 창 종료
    pub(super) fn close_all_gui_windows(&mut self) -> Result<(), String> {
        #[allow(unused_mut)]
        let mut result = self.gui.close();

        #[cfg(windows)]
        for gui in self.gui_windows.values_mut() {
            let closed = gui.close();

            if result.is_ok() {
                result = closed;
            }
        }

        result
    }

    // 특정 창의 Runtime 접근
    #[cfg(windows)]
    pub(super) fn gui_window_mut(&mut self, id: u16) -> Result<&mut GuiRuntime, String> {
        if id == self.gui_active_id {
            Ok(&mut self.gui)
        } else {
            self.gui_windows
                .get_mut(&id)
                .ok_or_else(|| format!("Unknown window ID {id}"))
        }
    }

    // 현재 작업 대상 창 변경
    #[cfg(windows)]
    pub(super) fn select_gui_window(&mut self, id: u16) -> Result<(), String> {
        if id == self.gui_active_id {
            return Ok(());
        }

        let next = self
            .gui_windows
            .remove(&id)
            .ok_or_else(|| format!("Unknown window ID {id}"))?;

        let old = std::mem::replace(&mut self.gui, next);

        self.gui_windows.insert(self.gui_active_id, old);

        self.gui_active_id = id;

        Ok(())
    }

    // 열린 창 개수
    #[cfg(windows)]
    pub(super) fn gui_window_count(&mut self) -> usize {
        let mut count = if self.gui.is_open() { 1 } else { 0 };

        for gui in self.gui_windows.values_mut() {
            if gui.is_open() {
                count += 1;
            }
        }

        count
    }

    // 이벤트 발생 위치 확인
    #[cfg(windows)]
    pub(super) fn gui_event_source(&self) -> Option<(u16, u16)> {
        self.fn_stack.iter().rev().find_map(|frame| {
            frame
                .event_dispatch
                .as_ref()
                .and_then(|event| event.gui_source)
        })
    }

    // 새 창 생성
    #[cfg(windows)]
    pub(super) fn open_gui_window(
        &mut self,
        id: u16,
        title: &str,
        width: i32,
        height: i32,
    ) -> Result<(), String> {
        self.sync_modal_windows()?;

        if self.graphics.is_some() {
            return Err("Cannot open GUI while SCREEN is active".into());
        }

        if self
            .gui_event_source()
            .is_some_and(|(source, _)| source == id)
        {
            return Err("Cannot reopen the source window during its callback".into());
        }

        let has_close_handler = self
            .gui_handlers
            .get(&(id, 0, GuiEventKind::FormClosed))
            .is_some_and(|handlers| !handlers.is_empty());

        if let Ok(gui) = self.gui_window_mut(id) {
            if gui.is_open() {
                return Err(format!("Window {id} is already open"));
            }

            if has_close_handler && gui.has_pending_gui_events() {
                return Err("Wait until the FormClosed event has been processed".into());
            }
        }

        if self.gui_window_count() >= 64 {
            return Err("Maximum of 64 GUI windows".into());
        }

        let mut next = GuiRuntime::default();

        next.open(title, width, height)?;

        self.modal_results.remove(&id);

        if id == self.gui_active_id {
            self.gui = next;
        } else {
            self.gui_windows.remove(&id);

            let old = std::mem::replace(&mut self.gui, next);

            self.gui_windows.insert(self.gui_active_id, old);

            self.gui_active_id = id;
        }

        // 이전 창의 이벤트 핸들러 제거
        self.gui_handlers.retain(|(window, _, _), _| *window != id);

        Ok(())
    }

    // 모든 창의 Windows 메시지 처리
    #[cfg(windows)]
    pub(super) fn poll_gui_windows(&mut self) -> Result<(), String> {
        self.sync_modal_windows()?;

        if self.gui_window_count() == 0 {
            return Ok(());
        }

        let quit =
            GuiRuntime::poll_windows(std::iter::once(&self.gui).chain(self.gui_windows.values()));

        self.sync_modal_windows()?;

        if quit {
            self.close_all_gui_windows()?;
        } else {
            self.gui.sync_layout()?;

            for gui in self.gui_windows.values_mut() {
                gui.sync_layout()?;
            }
        }

        Ok(())
    }

    // 여러 창의 이벤트를 순서대로 처리
    #[cfg(windows)]
    pub(super) fn next_multi_gui_event(&mut self) -> Option<(u16, u16, GuiEventKind)> {
        let mut ids: Vec<u16> = self.gui_windows.keys().copied().collect();

        ids.push(self.gui_active_id);
        ids.sort_unstable();

        // Round-robin 이벤트 처리
        let offset = ids.partition_point(|id| *id <= self.gui_event_cursor);

        let len = ids.len();

        ids.rotate_left(offset % len);

        for id in ids {
            let gui = self.gui_window_mut(id).ok()?;

            let open = gui.is_open();

            if let Some((control, event)) = gui.next_gui_event() {
                self.gui_event_cursor = id;

                return Some((id, control, event));
            }

            if !open {
                self.gui_handlers.retain(|(window, _, _), _| *window != id);

                if id != self.gui_active_id && id != 0 {
                    self.gui_windows.remove(&id);
                }
            }
        }

        None
    }

    // Opcode 실행
    pub(super) fn execute_multi_window(&mut self, opcode: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("GUI operations must run in the main task".into());
        }

        #[cfg(not(windows))]
        {
            let _ = opcode;

            Err("Multi-window GUI requires Windows".into())
        }

        #[cfg(windows)]
        {
            use Op::*;

            match opcode {
                GuiWindowOpen => {
                    let height = integer(self.pop_number()?, 100, 8192)?;

                    let width = integer(self.pop_number()?, 100, 8192)?;

                    let title = self.pop_text()?;

                    let id = window_id(self.pop_number()?)?;

                    if id == 0 {
                        return Err("Window ID 0 is reserved for GuiOpen".into());
                    }

                    self.open_gui_window(id, &title, width, height)?;
                }

                GuiWindowSelect => {
                    let id = window_id(self.pop_number()?)?;

                    if !self.gui_window_mut(id)?.is_open() {
                        return Err("GUI window is closed".into());
                    }

                    self.select_gui_window(id)?;
                }

                GuiWindowClose => {
                    let id = window_id(self.pop_number()?)?;

                    self.gui_window_mut(id)?.close()?;
                }

                GuiWindowIsOpen => {
                    let id = window_id(self.pop_number()?)?;

                    let open = self.gui_window_mut(id).is_ok_and(|gui| gui.is_open());

                    self.stack.push(Value::Boolean(open));
                }

                GuiCurrentWindow => {
                    self.stack.push(Value::Number(self.gui_active_id as f64));
                }

                GuiWindowCount => {
                    let count = self.gui_window_count();

                    self.stack.push(Value::Number(count as f64));
                }

                GuiWindowCloseAll => {
                    self.close_all_gui_windows()?;
                }

                GuiEventWindow | GuiEventControl => {
                    let (window, control) = self.gui_event_source().ok_or("No active GUI event")?;

                    let id = if opcode == GuiEventWindow {
                        window
                    } else {
                        control
                    };

                    self.stack.push(Value::Number(id as f64));
                }

                GuiWindowSetTitle => {
                    let title = self.pop_text()?;

                    let id = window_id(self.pop_number()?)?;

                    self.gui_window_mut(id)?.set_window_title(&title)?;
                }

                GuiWindowMove => {
                    let h = integer(self.pop_number()?, 100, 8192)?;

                    let w = integer(self.pop_number()?, 100, 8192)?;

                    let y = integer(self.pop_number()?, -32768, 32767)?;

                    let x = integer(self.pop_number()?, -32768, 32767)?;

                    let id = window_id(self.pop_number()?)?;

                    self.gui_window_mut(id)?.move_window(x, y, w, h)?;
                }

                GuiWindowVisible => {
                    let Value::Boolean(visible) = self.pop()? else {
                        return Err("Expected Boolean".into());
                    };

                    let id = window_id(self.pop_number()?)?;

                    self.gui_window_mut(id)?.set_window_visible(visible)?;
                }

                GuiWindowFocus => {
                    let id = window_id(self.pop_number()?)?;

                    let focused = self.gui_window_mut(id)?.focus_window()?;

                    self.stack.push(Value::Boolean(focused));
                }

                _ => unreachable!("Invalid multi-window opcode"),
            }

            Ok(VmStatus::Running)
        }
    }
}
