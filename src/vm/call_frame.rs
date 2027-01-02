// Procedure calls and local frame storage.
use super::{FnFrame, Op, Value, Vm, VmStatus};

impl Vm {
    pub(super) fn execute_call_frame(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            DefineFn => {
                let definition = self.arg()?;

                let function = self
                    .chunk
                    .functions
                    .get(definition)
                    .ok_or("invalid function definition")?;

                let active = self
                    .fn_defined
                    .get_mut(function.slot)
                    .ok_or("invalid function slot")?;

                *active = Some(definition);
            }

            CallUser => {
                let call_site = self.instruction_start;

                let operand = self.arg()?;

                let slot = operand >> 8;
                let argc = operand & 0xff;

                self.call_user_function(slot, argc, call_site)?;
            }

            GetLocal => {
                let slot = self.arg()?;
                let value = self
                    .fn_stack
                    .last()
                    .and_then(|frame| frame.args.get(slot))
                    .ok_or("invalid local slot")?
                    .clone();

                self.stack.push(value);
            }

            SetLocal => {
                let slot = self.arg()?;
                let value = self.pop()?;
                let frame = self.fn_stack.last_mut().ok_or("missing function frame")?;
                let kind = *frame.local_types.get(slot).ok_or("invalid local slot")?;

                *frame.args.get_mut(slot).ok_or("invalid local slot")? = kind.coerce(value)?;
            }

            ReturnFn => {
                self.return_user_function()?;
            }
            _ => unreachable!("opcode routed to wrong call_frame handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn call_user_function(
        &mut self,
        slot: usize,
        argc: usize,
        call_site: usize,
    ) -> Result<(), String> {
        let definition = self
            .fn_defined
            .get(slot)
            .copied()
            .flatten()
            .ok_or("Undefined user function")?;

        let function = self
            .chunk
            .functions
            .get(definition)
            .ok_or("invalid function definition")?;

        // 기존 DEF FN만 재귀 호출 금지
        if !function.modern && self.fn_stack.iter().any(|f| f.slot == slot) {
            return Err("Illegal function call: recursive DEF FN".into());
        }

        if self.fn_stack.len() >= 128 {
            return Err("Out of memory: function stack overflow".into());
        }

        if argc != function.params.len() {
            return Err("Wrong number of function arguments".into());
        }

        let stack_base = self
            .stack
            .len()
            .checked_sub(argc)
            .ok_or("stack underflow")?;

        let mut args = self
            .stack
            .split_off(stack_base)
            .into_iter()
            .zip(function.params.iter().copied())
            .map(|(value, kind)| kind.coerce(value))
            .collect::<Result<Vec<Value>, String>>()?;

        if self.chunk.method_slots.contains(&slot) {
            let receiver = args.first().ok_or("Missing method receiver")?;
            self.object_index(receiver)?;
        }

        // 매개변수 이후의 지역 변수 초기화
        args.extend(
            function
                .local_types
                .iter()
                .skip(argc)
                .map(|kind| kind.default_value()),
        );

        let entry = function.entry;

        self.fn_stack.push(FnFrame {
            slot,
            return_ip: self.ip,
            call_site,
            stack_base,
            args,
            local_types: function.local_types.clone(),
            result_type: function.result_type,
            modern: function.modern,
            returns_value: function.returns_value,
            event_dispatch: None,
        });

        self.jump(entry)
    }

    pub(super) fn return_user_function(&mut self) -> Result<(), String> {
        let (stack_base, result_type, returns_value) = self
            .fn_stack
            .last()
            .map(|f| (f.stack_base, f.result_type, f.returns_value))
            .ok_or("RETURN without function call")?;

        if self.stack.len() != stack_base + (returns_value as usize) {
            return Err("invalid function stack".into());
        }

        let result = if returns_value {
            Some(result_type.coerce(self.pop()?)?)
        } else {
            None
        };

        self.finish_or_defer_return(result)
    }

    pub(super) fn complete_user_return(&mut self, result: Option<Value>) -> Result<(), String> {
        let frame = self.fn_stack.last().ok_or("missing function frame")?;

        // 기존 함수 스택 검증
        if self.stack.len() != frame.stack_base || result.is_some() != frame.returns_value {
            return Err("invalid function stack".into());
        }

        // 현재 Call Frame 제거
        let frame = self.fn_stack.pop().ok_or("missing function frame")?;

        // ★ 추가: 비동기 Task의 최상위 함수 종료 처리
        if self.active_task != 0 && self.fn_stack.is_empty() {
            return self
                .complete_task(result.ok_or_else(|| "Async function returned no value".into()));
        }

        // 기존 일반 함수 반환값 처리
        if let Some(result) = result {
            self.stack.push(result);
        }

        // 기존 호출 위치로 복귀
        self.jump(frame.return_ip)?;

        // 기존 Event 실행 기능 유지
        if let Some(dispatch) = frame.event_dispatch {
            self.continue_event(dispatch)?;
        }

        Ok(())
    }
}
