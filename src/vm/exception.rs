use super::{ExceptionPhase, ExceptionRecord, Op, PendingExit, TryFrame, Value, Vm, VmStatus};

impl Vm {
    pub(super) fn execute_exception(&mut self, opcode: Op) -> Result<VmStatus, String> {
        match opcode {
            Op::EnterTry => {
                let region = self.arg()?;

                if self.chunk.try_regions.get(region).is_none() {
                    return Err("Invalid TRY region".into());
                }

                if self.try_stack.len() >= 1024 {
                    return Err("TRY stack overflow".into());
                }

                self.try_stack.push(TryFrame {
                    region,
                    frame_depth: self.fn_stack.len(),
                    stack_depth: self.stack.len(),
                    phase: ExceptionPhase::Body,
                    caught: None,
                    pending: None,
                });
            }

            Op::LeaveTry => self.leave_try()?,

            Op::EndFinally => self.end_finally()?,

            Op::GetException => {
                let frame = self.try_stack.last().ok_or("CATCH without TRY")?;

                if frame.frame_depth != self.fn_stack.len() || frame.phase != ExceptionPhase::Catch
                {
                    return Err("GETEXCEPTION outside CATCH".into());
                }

                let message = frame
                    .caught
                    .as_ref()
                    .ok_or("Missing caught exception")?
                    .message
                    .clone();

                self.stack.push(Value::Text(message));
            }

            Op::Throw => {
                return Err(self.pop_text()?);
            }

            _ => unreachable!("opcode routed to wrong exception handler"),
        }

        Ok(VmStatus::Running)
    }

    pub(super) fn dispatch_exception(
        &mut self,
        exception: ExceptionRecord,
    ) -> Result<Option<ExceptionRecord>, String> {
        loop {
            let Some(frame) = self.try_stack.last_mut() else {
                return Ok(Some(exception));
            };

            if frame.frame_depth > self.fn_stack.len() || frame.stack_depth > self.stack.len() {
                return Err("Invalid exception frame depth".into());
            }

            let region = self
                .chunk
                .try_regions
                .get(frame.region)
                .copied()
                .ok_or("Invalid TRY region")?;

            // 실패한 함수의 Call Frame 제거
            self.fn_stack.truncate(frame.frame_depth);

            // Operand Stack 복구
            self.stack.truncate(frame.stack_depth);

            if frame.phase == ExceptionPhase::Body {
                if let Some(target) = region.catch_ip {
                    frame.phase = ExceptionPhase::Catch;
                    frame.caught = Some(exception);
                    frame.pending = None;

                    self.jump(target as usize)?;

                    return Ok(None);
                }
            }

            if frame.phase != ExceptionPhase::Finally {
                if let Some(target) = region.finally_ip {
                    frame.phase = ExceptionPhase::Finally;
                    frame.caught = None;

                    frame.pending = Some(PendingExit::Exception(exception));

                    self.jump(target as usize)?;

                    return Ok(None);
                }
            }

            self.try_stack.pop();
        }
    }

    fn leave_try(&mut self) -> Result<(), String> {
        let frame = self.try_stack.last_mut().ok_or("LEAVETRY without TRY")?;

        if frame.frame_depth != self.fn_stack.len()
            || frame.stack_depth != self.stack.len()
            || frame.phase == ExceptionPhase::Finally
        {
            return Err("Invalid TRY frame".into());
        }

        let region = self
            .chunk
            .try_regions
            .get(frame.region)
            .copied()
            .ok_or("Invalid TRY region")?;

        if let Some(target) = region.finally_ip {
            frame.phase = ExceptionPhase::Finally;

            frame.caught = None;

            frame.pending = Some(PendingExit::Normal);

            self.jump(target as usize)
        } else {
            self.try_stack.pop();

            self.jump(region.end_ip as usize)
        }
    }

    fn end_finally(&mut self) -> Result<(), String> {
        let frame = self.try_stack.last().ok_or("ENDFINALLY without TRY")?;

        if frame.phase != ExceptionPhase::Finally
            || frame.frame_depth != self.fn_stack.len()
            || frame.stack_depth != self.stack.len()
        {
            return Err("Invalid FINALLY frame".into());
        }

        let region = self
            .chunk
            .try_regions
            .get(frame.region)
            .copied()
            .ok_or("Invalid TRY region")?;

        let frame = self.try_stack.pop().ok_or("Missing TRY frame")?;

        match frame.pending.ok_or("Missing FINALLY continuation")? {
            PendingExit::Normal => self.jump(region.end_ip as usize),

            PendingExit::Return(result) => self.finish_or_defer_return(result),

            PendingExit::Exception(exception) => {
                let message = exception.message.clone();

                self.propagating_exception = Some(exception);

                Err(message)
            }
        }
    }

    pub(super) fn finish_or_defer_return(&mut self, result: Option<Value>) -> Result<(), String> {
        let depth = self.fn_stack.len();

        while let Some(frame) = self.try_stack.last_mut() {
            if frame.frame_depth != depth {
                break;
            }

            if self.stack.len() != frame.stack_depth {
                return Err("invalid TRY return stack".into());
            }

            if frame.phase == ExceptionPhase::Finally {
                return Err("RETURN is not allowed inside FINALLY".into());
            }

            let region = self
                .chunk
                .try_regions
                .get(frame.region)
                .copied()
                .ok_or("Invalid TRY region")?;

            if let Some(target) = region.finally_ip {
                frame.phase = ExceptionPhase::Finally;

                frame.caught = None;

                frame.pending = Some(PendingExit::Return(result));

                return self.jump(target as usize);
            }

            self.try_stack.pop();
        }

        self.complete_user_return(result)
    }
}
