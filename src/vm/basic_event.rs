use super::{EventDispatch, Op, Vm, VmStatus};

impl Vm {
    pub(super) fn continue_event(&mut self, mut dispatch: EventDispatch) -> Result<(), String> {
        #[cfg(windows)]
        if let Some((window, _)) = dispatch.gui_source {
            self.select_gui_window(window)?;
        }

        let Some(handler_slot) = dispatch.handlers.pop_front() else {
            return Ok(());
        };

        let argc = dispatch.args.len();

        self.stack.extend(dispatch.args.iter().cloned());
        self.call_user_function(handler_slot, argc, dispatch.call_site)?;
        self.fn_stack
            .last_mut()
            .ok_or("Missing event handler frame")?
            .event_dispatch = Some(dispatch);

        Ok(())
    }

    pub(super) fn execute_event(&mut self, opcode: Op) -> Result<VmStatus, String> {
        let call_site = self.instruction_start;
        let operand = self.arg()?;

        match opcode {
            Op::AddHandler | Op::RemoveHandler => {
                let binding = self
                    .chunk
                    .event_bindings
                    .get(operand)
                    .ok_or("Invalid event binding")?;

                let event_id = binding.event_id;
                let handler_slot = binding.handler_slot;

                let class_id = self
                    .chunk
                    .events
                    .get(event_id as usize)
                    .ok_or("Invalid event")?
                    .class_id;

                let receiver = self.pop()?;
                let id = self.object_index(&receiver)?;

                let instance = &mut self.objects[id];

                if instance.type_id != class_id {
                    return Err("Invalid event source class".into());
                }

                if opcode == Op::AddHandler {
                    let handlers = instance.event_handlers.entry(event_id).or_default();

                    // 중복 핸들러 등록 방지
                    if !handlers.contains(&handler_slot) {
                        if handlers.len() >= 1024 {
                            return Err("Too many event handlers".into());
                        }

                        handlers.push(handler_slot);
                    }
                } else if let Some(handlers) = instance.event_handlers.get_mut(&event_id) {
                    // 등록된 핸들러 제거
                    handlers.retain(|&slot| slot != handler_slot);
                }
            }

            Op::RaiseEvent => {
                let event_id = u32::try_from(operand).map_err(|_| "Invalid event")?;

                self.raise_event(event_id, call_site)?;
            }

            _ => unreachable!("opcode routed to wrong event handler"),
        }

        Ok(VmStatus::Running)
    }

    fn raise_event(&mut self, event_id: u32, call_site: usize) -> Result<(), String> {
        let event = self
            .chunk
            .events
            .get(event_id as usize)
            .ok_or("Invalid event")?;

        let class_id = event.class_id;
        let params = event.params.clone();

        // 객체 참조(Me) + 이벤트 매개변수 개수
        let count = params.len() + 1;
        let base = self
            .stack
            .len()
            .checked_sub(count)
            .ok_or("Event stack underflow")?;
        let mut values = self.stack.split_off(base).into_iter();
        let receiver = values.next().ok_or("Missing event receiver")?;
        let id = self.object_index(&receiver)?;

        if self.objects[id].type_id != class_id {
            return Err("Invalid event source class".into());
        }

        // 이벤트 매개변수 자료형 검사 및 변환
        let args = values
            .zip(params)
            .map(|(value, kind)| kind.coerce(value))
            .collect::<Result<Vec<_>, String>>()?;

        // 현재 등록된 이벤트 처리 함수 목록 복사
        let handlers = self.objects[id]
            .event_handlers
            .get(&event_id)
            .cloned()
            .unwrap_or_default()
            .into();

        self.continue_event(EventDispatch {
            handlers,
            args,
            call_site,

            #[cfg(windows)]
            gui_source: None,
        })
    }
}
