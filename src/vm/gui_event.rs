use super::{ Vm, Op, EventDispatch };

use crate::gui::GuiEventKind;

use std::{ thread, time::Duration };

fn event_control_id(number: f64) -> Result<u16, String> {
    if !number.is_finite() || number.fract() != 0.0 || !(0.0..=32767.0).contains(&number) {
        return Err("Invalid GUI event control ID".into());
    }

    Ok(number as u16)
}

impl Vm {
    pub(super) fn in_gui_callback(&self) -> bool {
        self.fn_stack
            .iter()
            .any(|frame| {
                frame.event_dispatch
                    .as_ref()
                    .is_some_and(|dispatch| {
                        self.chunk.code.get(dispatch.call_site) == Some(&(Op::GuiRun as u8))
                    })
            })
    }

    pub(super) fn execute_gui_handler(&mut self, opcode: Op) -> Result<(), String> {
        let slot = self.arg()?;
        let event_name = self.pop_text()?;
        let id = event_control_id(self.pop_number()?)?;
        let event = GuiEventKind::parse(&event_name)?;

        if opcode == Op::GuiAddHandler {
            self.gui.validate_gui_event(id, event)?;
        }

        let function = self.chunk.functions
            .iter()
            .find(|function| { function.slot == slot })
            .ok_or("Unknown GUI event handler")?;

        // 인수가 없는 일반 SUB만 등록
        if
            function.returns_value ||
            !function.modern ||
            !function.params.is_empty() ||
            self.chunk.method_slots.contains(&slot) ||
            self.chunk.async_slots.contains(&slot) ||
            self.chunk.closure_captures.contains_key(&slot)
        {
            return Err("GUI event handler must be a parameterless SUB".into());
        }

        match opcode {
            Op::GuiAddHandler => {
                let handlers = self.gui_handlers.entry((id, event)).or_default();

                if !handlers.contains(&slot) {
                    if handlers.len() >= 1024 {
                        return Err("Too many GUI event handlers".into());
                    }

                    handlers.push(slot);
                }
            }

            Op::GuiRemoveHandler => {
                if let Some(handlers) = self.gui_handlers.get_mut(&(id, event)) {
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

        // 현재 GuiRun Opcode 위치
        let call_site = self.ip.checked_sub(1).ok_or("Invalid GUI call site")?;

        loop {
            self.gui.poll()?;

            while let Some((id, event)) = self.gui.next_gui_event() {
                let handlers = self.gui_handlers.get(&(id, event)).cloned().unwrap_or_default();

                if handlers.is_empty() {
                    continue;
                }

                // 콜백 종료 후 GuiRun으로 복귀하도록 설정
                self.jump(call_site)?;

                return self.continue_event(EventDispatch {
                    handlers: handlers.into(),

                    args: Vec::new(),

                    call_site,
                });
            }

            // FormClosed 이벤트까지 처리한 후 종료
            if !self.gui.is_open() {
                self.gui_handlers.clear();

                return Ok(());
            }

            thread::sleep(Duration::from_millis(8));
        }
    }
}
