use std::mem;
use std::time::{Duration, Instant};

use super::{ErrorFrame, ExceptionRecord, FnFrame, Op, ReturnFrame, TryFrame, Value, Vm, VmStatus};

const MAX_TASKS: usize = 4096;

// Task별 독립적인 실행 환경
#[derive(Default)]
pub(super) struct ExecutionState {
    ip: usize,
    stack: Vec<Value>,
    fn_stack: Vec<FnFrame>,
    try_stack: Vec<TryFrame>,
    propagating_exception: Option<ExceptionRecord>,
    return_stack: Vec<ReturnFrame>,
    error_handler: Option<usize>,
    error_frame: Option<ErrorFrame>,
    last_error_code: u32,
    last_error_line: u32,
}

// Task의 실행 상태
pub(super) enum TaskState {
    Pending {
        slot: usize,
        args: Vec<Value>,
        call_site: usize,
    },

    Running,

    Waiting {
        context: ExecutionState,
        target: usize,
        await_offset: usize,
    },

    Timer(Instant),

    Finished(Result<Value, String>),
}

impl Vm {
    fn take_execution(&mut self) -> ExecutionState {
        ExecutionState {
            ip: mem::take(&mut self.ip),
            stack: mem::take(&mut self.stack),
            fn_stack: mem::take(&mut self.fn_stack),
            try_stack: mem::take(&mut self.try_stack),
            propagating_exception: self.propagating_exception.take(),
            return_stack: mem::take(&mut self.return_stack),
            error_handler: self.error_handler.take(),
            error_frame: self.error_frame.take(),
            last_error_code: mem::take(&mut self.last_error_code),
            last_error_line: mem::take(&mut self.last_error_line),
        }
    }

    fn restore_execution(&mut self, state: ExecutionState) {
        self.ip = state.ip;
        self.stack = state.stack;
        self.fn_stack = state.fn_stack;
        self.try_stack = state.try_stack;
        self.propagating_exception = state.propagating_exception;
        self.return_stack = state.return_stack;
        self.error_handler = state.error_handler;
        self.error_frame = state.error_frame;
        self.last_error_code = state.last_error_code;
        self.last_error_line = state.last_error_line;
    }

    fn add_task(&mut self, state: TaskState) -> Result<(), String> {
        if self.tasks.len() >= MAX_TASKS {
            return Err("Task allocation limit exceeded".into());
        }

        let id = self.tasks.len();

        self.tasks.push(state);

        self.stack.push(Value::Task(Some(id)));

        Ok(())
    }

    pub(super) fn execute_task(&mut self, opcode: Op) -> Result<VmStatus, String> {
        match opcode {
            // 미초기화 Task
            Op::NullTask => {
                self.stack.push(Value::Task(None));
            }

            // 반환값 제거
            Op::Discard => {
                self.pop()?;
            }

            // 비동기 함수 Task 생성
            Op::SpawnTask => {
                let call_site = self.ip - 1;
                let operand = self.arg()?;
                let slot = operand >> 8;
                let argc = operand & 0xff;

                if !self.chunk.async_slots.contains(&slot) {
                    return Err("Invalid async function".into());
                }

                let start = self
                    .stack
                    .len()
                    .checked_sub(argc)
                    .ok_or("stack underflow")?;
                let args = self.stack.split_off(start);

                self.add_task(TaskState::Pending {
                    slot,
                    args,
                    call_site,
                })?;
            }

            // 타이머 Task 생성
            Op::DelayTask => {
                let ms = self.pop_number()?;

                if !ms.is_finite() || ms.fract() != 0.0 || !(0.0..=86_400_000.0).contains(&ms) {
                    return Err("Delay requires integer milliseconds between 0 and 86400000".into());
                }

                let deadline = Instant::now()
                    .checked_add(Duration::from_millis(ms as u64))
                    .ok_or("Delay duration overflow")?;

                self.add_task(TaskState::Timer(deadline))?;
            }

            // Task 완료 대기
            Op::AwaitTask => {
                let offset = self.ip - 1;

                let Value::Task(id) = self.pop()? else {
                    return Err("AWAIT requires Task".into());
                };

                let id = id.ok_or("Task variable not set")?;

                if id == 0 || id >= self.tasks.len() {
                    return Err("Invalid Task".into());
                }

                self.refresh_timers();

                // 이미 완료된 Task인지 확인
                match &self.tasks[id] {
                    TaskState::Finished(result) => {
                        match result.clone() {
                            Ok(value) => {
                                self.stack.push(value);
                            }

                            Err(message) => {
                                self.propagating_exception = Some(ExceptionRecord {
                                    message: message.clone(),
                                    offset,
                                });

                                return Err(message);
                            }
                        }

                        return Ok(VmStatus::Running);
                    }

                    _ => {}
                }

                // 순환 대기 검사
                let mut target = id;

                loop {
                    if target == self.active_task {
                        return Err("Circular task await".into());
                    }

                    match &self.tasks[target] {
                        TaskState::Waiting { target: next, .. } => {
                            target = *next;
                        }

                        _ => {
                            break;
                        }
                    }
                }

                // 현재 Task 실행 환경 저장
                let context = self.take_execution();

                self.tasks[self.active_task] = TaskState::Waiting {
                    context,
                    target: id,
                    await_offset: offset,
                };

                // 다른 Task로 전환
                self.schedule_task()?;
            }

            _ => {
                return Err("Invalid task instruction".into());
            }
        }

        Ok(VmStatus::Running)
    }

    fn refresh_timers(&mut self) {
        let now = Instant::now();

        for task in &mut self.tasks {
            if matches!(
                task,
                TaskState::Timer(deadline)
                    if *deadline <= now
            ) {
                *task = TaskState::Finished(Ok(Value::Boolean(true)));
            }
        }
    }

    pub(super) fn complete_task(&mut self, result: Result<Value, String>) -> Result<(), String> {
        if self.active_task == 0 {
            return Err("Cannot complete main execution as a task".into());
        }

        self.tasks[self.active_task] = TaskState::Finished(result);
        self.take_execution();
        self.schedule_task()
    }

    fn schedule_task(&mut self) -> Result<(), String> {
        loop {
            self.refresh_timers();

            // 완료된 Task를 기다리는 실행 환경 검색
            let ready = self.tasks.iter().enumerate().find_map(|(id, state)| {
                if let TaskState::Waiting { target, .. } = state {
                    if let Some(TaskState::Finished(result)) = self.tasks.get(*target) {
                        return Some((id, result.clone()));
                    }
                }

                None
            });

            // 대기 중이던 Task 재개
            if let Some((id, result)) = ready {
                let state = mem::replace(&mut self.tasks[id], TaskState::Running);

                let TaskState::Waiting {
                    context,
                    await_offset,
                    ..
                } = state
                else {
                    return Err("Invalid waiting task".into());
                };

                self.active_task = id;
                self.restore_execution(context);

                match result {
                    Ok(value) => {
                        self.stack.push(value);
                    }

                    Err(error) => {
                        self.task_resume_error = Some((await_offset, error));
                    }
                }

                return Ok(());
            }

            // 아직 시작하지 않은 Task 검색
            if let Some(id) = self
                .tasks
                .iter()
                .position(|state| matches!(state, TaskState::Pending { .. }))
            {
                let state = mem::replace(&mut self.tasks[id], TaskState::Running);

                let TaskState::Pending {
                    slot,
                    args,
                    call_site,
                } = state
                else {
                    return Err("Invalid pending task".into());
                };

                self.active_task = id;
                // 새로운 독립 실행 환경 생성
                self.restore_execution(ExecutionState::default());

                let argc = args.len();

                self.stack = args;

                // 기존 Call Frame으로 함수 실행
                if let Err(error) = self.call_user_function(slot, argc, call_site) {
                    self.tasks[id] = TaskState::Finished(Err(error));
                    self.take_execution();

                    continue;
                }

                return Ok(());
            }

            // 실행 가능한 코드가 없다면
            // 가장 가까운 타이머 완료 시각 검색
            let deadline = self
                .tasks
                .iter()
                .filter_map(|state| match state {
                    TaskState::Timer(deadline) => Some(*deadline),

                    _ => None,
                })
                .min();

            if let Some(deadline) = deadline {
                std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
            } else {
                return Err("Task scheduler has no runnable execution".into());
            }
        }
    }
}
