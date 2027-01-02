use super::{EventDispatch, Op, Vm};

use crate::gui::GuiEventKind;

use std::{thread, time::Duration};

fn event_control_id(number: f64) -> Result<u16, String> {
    if !number.is_finite() || number.fract() != 0.0 || !(0.0..=32767.0).contains(&number) {
        return Err("Invalid GUI event control ID".into());
    }

    Ok(number as u16)
}

impl Vm {
    pub(super) fn in_gui_callback(&self) -> bool {
        self.gui_event_source().is_some()
    }

    pub(super) fn execute_gui_handler(&mut self, opcode: Op) -> Result<(), String> {
        let slot = self.arg()?;
        let event_name = self.pop_text()?;
        let id = event_control_id(self.pop_number()?)?;
        let event = GuiEventKind::parse(&event_name)?;

        if opcode == Op::GuiAddHandler {
            self.gui.validate_gui_event(id, event)?;
        }

        let function = self
            .chunk
            .functions
            .iter()
            .find(|function| function.slot == slot)
            .ok_or("Unknown GUI event handler")?;

        // 인수가 없는 일반 SUB만 등록
        if function.returns_value
            || !function.modern
            || !function.params.is_empty()
            || self.chunk.method_slots.contains(&slot)
            || self.chunk.async_slots.contains(&slot)
            || self.chunk.closure_captures.contains_key(&slot)
        {
            return Err("GUI event handler must be a parameterless SUB".into());
        }

        match opcode {
            Op::GuiAddHandler => {
                let handlers = self
                    .gui_handlers
                    .entry((self.gui_active_id, id, event))
                    .or_default();

                if !handlers.contains(&slot) {
                    if handlers.len() >= 1024 {
                        return Err("Too many GUI event handlers".into());
                    }

                    handlers.push(slot);
                }
            }

            Op::GuiRemoveHandler => {
                if let Some(handlers) = self.gui_handlers.get_mut(&(self.gui_active_id, id, event))
                {
                    handlers.retain(|&handler| handler != slot);
                }
            }

            _ => {
                unreachable!("Invalid GUI handler opcode");
            }
        }

        Ok(())
    }

    pub(super) fn run_gui_events(&mut self) -> Result<(), String> {
        if self.in_gui_callback() {
            return Err("GUIRUN cannot be called inside a GUI callback".into());
        }

        let call_site = self.instruction_start;

        loop {
            if self.debugger.is_some() {
                self.debug_before(call_site, true)?;
            }
            // Windows 메시지 및 Layout 처리
            self.poll_gui_windows()?;

            // Worker 실행 기회 제공
            if self.gui_task_turn && self.gui_window_count() != 0 {
                self.gui_task_turn = false;

                if self.yield_gui_tasks(call_site)? {
                    return Ok(());
                }
            }

            // GUI 이벤트 처리
            while let Some((window, id, event)) = self.next_multi_gui_event() {
                let handlers = self
                    .gui_handlers
                    .get(&(window, id, event))
                    .cloned()
                    .unwrap_or_default();

                if handlers.is_empty() {
                    continue;
                }

                // 다음 반복에서는 Worker에 실행 기회 제공
                self.gui_task_turn = true;
                self.jump(call_site)?;

                return self.continue_event(EventDispatch {
                    handlers: handlers.into(),
                    args: Vec::new(),
                    call_site,

                    gui_source: Some((window, id)),
                });
            }

            // 모든 Form 종료 여부
            if self.gui_window_count() == 0 {
                self.gui_handlers.clear();

                return Ok(());
            }

            // GUI 이벤트가 없다면 Worker 실행
            self.gui_task_turn = false;

            if self.yield_gui_tasks(call_site)? {
                return Ok(());
            }

            self.gui_task_turn = true;

            thread::sleep(Duration::from_millis(8));
        }
    }
}
