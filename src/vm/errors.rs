// Legacy error handlers and RESUME.
use super::{ErrorFrame, Op, Vm, VmStatus};

impl Vm {
    pub(super) fn execute_errors(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            SetErrorHandler => {
                let target = self.arg()?;

                self.error_handler = Some(target);
            }

            ClearErrorHandler => {
                self.error_handler = None;

                // 오류 처리 루틴 내부에서 비활성화하면
                // 원래 오류를 다시 발생시킴
                if let Some(frame) = self.error_frame.take() {
                    return Err(format!("line {}: {}", frame.line, frame.message));
                }
            }

            Resume => {
                self.resume_error(None, false)?;
            }

            ResumeNext => {
                self.resume_error(None, true)?;
            }

            ResumeAt => {
                let target = self.arg()?;
                self.resume_error(Some(target), false)?;
            }

            RaiseError => {
                let n = self.pop_number()?.round();

                if !n.is_finite() || !(1.0..=254.0).contains(&n) {
                    return Err("Illegal function call".into());
                }

                let code = n as u32;

                return Err(format!("BASIC error {code}"));
            }
            _ => unreachable!("opcode routed to wrong errors handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn make_error_frame(&self, offset: usize, message: String) -> ErrorFrame {
        let line = self.chunk.lines.get(offset).copied().unwrap_or(0);

        // 중첩 IF 등의 경우 가장 안쪽 문장 선택
        let statement = self
            .chunk
            .statements
            .iter()
            .filter(|s| offset >= s.start && offset < s.end)
            .max_by_key(|s| s.start);

        let last_start = self
            .instruction_starts
            .as_ref()
            .ok()
            .and_then(|starts| starts.iter().rposition(|&start| start))
            .unwrap_or(offset);

        let (retry, next) = match statement {
            Some(s) => (s.start, s.end),

            None => (offset, last_start),
        };

        let next = next.min(last_start);

        ErrorFrame {
            line,
            retry,
            next,
            message,
        }
    }

    pub(super) fn resume_error(
        &mut self,
        explicit: Option<usize>,
        resume_next: bool,
    ) -> Result<(), String> {
        let frame = self.error_frame.take().ok_or("RESUME without error")?;

        let target = if let Some(address) = explicit {
            address
        } else if resume_next {
            frame.next
        } else {
            frame.retry
        };

        self.stack.clear();

        self.jump(target)
    }
}
