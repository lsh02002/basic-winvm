use std::mem;
use std::time::{Duration, Instant};

use super::{ErrorFrame, ExceptionRecord, FnFrame, Op, ReturnFrame, TryFrame, Value, Vm, VmStatus};

const MAX_TASKS: usize = 4096;

// Task별 독립적인 실행 환경
#[derive(Default)]
pub(super) struct ExecutionState {
    ip: usize,
    instruction_start: usize,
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

    #[cfg(windows)]
    Ready(ExecutionState),
    #[cfg(windows)]
    GuiIdle(ExecutionState),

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
            instruction_start: mem::take(&mut self.instruction_start),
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
        self.instruction_start = state.instruction_start;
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
                let call_site = self.instruction_start;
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

            Op::TaskIsDone | Op::TaskHasFailed | Op::TaskStatus => {
                let Value::Task(id) = self.pop()? else {
                    return Err("Expected Task".into());
                };

                let id = id.ok_or("Task variable not set")?;

                if id == 0 || id >= self.tasks.len() {
                    return Err("Invalid Task".into());
                }

                self.refresh_timers();

                let state = &self.tasks[id];

                let value = match opcode {
                    Op::TaskIsDone => Value::Boolean(matches!(state, TaskState::Finished(_))),

                    Op::TaskHasFailed => {
                        Value::Boolean(matches!(state, TaskState::Finished(Err(_))))
                    }

                    Op::TaskStatus => {
                        let status = match state {
                            TaskState::Pending { .. } => "Pending",
                            TaskState::Running => "Running",

                            #[cfg(windows)]
                            TaskState::Ready(_) => "Ready",
                            #[cfg(windows)]
                            TaskState::GuiIdle(_) => "GuiIdle",
                            TaskState::Waiting { .. } => "Waiting",
                            TaskState::Timer(_) => "Timer",
                            TaskState::Finished(Ok(_)) => "Finished",
                            TaskState::Finished(Err(_)) => "Failed",
                        };

                        Value::Text(status.into())
                    }

                    _ => unreachable!(),
                };

                self.stack.push(value);
            }

            // Task 완료 대기
            Op::AwaitTask => {
                let offset = self.instruction_start;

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
                self.schedule_task(true)?;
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
        self.schedule_task(true)
    }

    fn schedule_task(&mut self, resume_gui: bool) -> Result<(), String> {
        #[cfg(not(windows))]
        let _ = resume_gui;

        loop {
            self.refresh_timers();

            #[cfg(windows)]
            if resume_gui && self.resume_gui_idle() {
                return Ok(());
            }

            // 실행 가능한 Task 선택
            if let Some(id) = self.runnable_task() {
                let state = mem::replace(&mut self.tasks[id], TaskState::Running);

                self.active_task = id;

                if id != 0 {
                    self.task_cursor = id;
                }

                #[cfg(windows)]
                {
                    self.task_slice = 0;
                }

                match state {
                    // 일시 정지된 Worker 재개
                    #[cfg(windows)]
                    TaskState::Ready(context) => {
                        self.restore_execution(context);

                        return Ok(());
                    }

                    // Await 완료 Task 복구
                    TaskState::Waiting {
                        context,
                        target,
                        await_offset,
                    } => {
                        let TaskState::Finished(result) = &self.tasks[target] else {
                            return Err("Await target is not finished".into());
                        };

                        let result = result.clone();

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

                    // 새로운 Task 실행
                    TaskState::Pending {
                        slot,
                        args,
                        call_site,
                    } => {
                        self.restore_execution(ExecutionState::default());

                        let argc = args.len();

                        self.stack = args;

                        if let Err(error) = self.call_user_function(slot, argc, call_site) {
                            self.tasks[id] = TaskState::Finished(Err(error));

                            self.take_execution();

                            continue;
                        }

                        return Ok(());
                    }

                    _ => {
                        return Err("Invalid runnable task state".into());
                    }
                }
            }

            // 실행 가능한 Worker가 없다면 GUI로 복귀
            #[cfg(windows)]
            if self.resume_gui_idle() {
                return Ok(());
            }

            // 가장 가까운 Timer 검색
            let deadline = self
                .tasks
                .iter()
                .filter_map(|state| match state {
                    TaskState::Timer(deadline) => Some(*deadline),

                    _ => None,
                })
                .min();

            if let Some(deadline) = deadline {
                let duration = deadline.saturating_duration_since(Instant::now());

                // GUI가 열려 있으면 긴 sleep 방지
                #[cfg(windows)]
                if self.gui_window_count() != 0 {
                    self.poll_gui_windows()?;

                    std::thread::sleep(duration.min(Duration::from_millis(8)));

                    continue;
                }

                std::thread::sleep(duration);
            } else {
                return Err("Task scheduler has no runnable execution".into());
            }
        }
    }

    fn is_runnable(&self, id: usize) -> bool {
        match &self.tasks[id] {
            TaskState::Pending { .. } => true,

            #[cfg(windows)]
            TaskState::Ready(_) => true,

            TaskState::Waiting { target, .. } => {
                matches!(self.tasks.get(*target), Some(TaskState::Finished(_)))
            }

            _ => false,
        }
    }

    // Round-robin 방식으로 실행할 Task 선택
    fn runnable_task(&self) -> Option<usize> {
        if self.is_runnable(0) {
            return Some(0);
        }

        let len = self.tasks.len();

        (1..=len)
            .map(|offset| (self.task_cursor + offset) % len)
            .find(|&id| id != 0 && self.is_runnable(id))
    }

    // GUI 메인 실행 환경 복구
    #[cfg(windows)]
    fn resume_gui_idle(&mut self) -> bool {
        if !matches!(&self.tasks[0], TaskState::GuiIdle(_)) {
            return false;
        }

        let state = mem::replace(&mut self.tasks[0], TaskState::Running);
        let TaskState::GuiIdle(context) = state else {
            unreachable!()
        };

        self.active_task = 0;
        self.restore_execution(context);

        true
    }

    // GUI에서 Worker Task 실행
    #[cfg(windows)]
    pub(super) fn yield_gui_tasks(&mut self, call_site: usize) -> Result<bool, String> {
        self.refresh_timers();

        if self.runnable_task().is_none() {
            return Ok(false);
        }

        // Worker 실행 후 GuiRun으로 복귀
        self.jump(call_site)?;

        let context = self.take_execution();

        self.tasks[0] = TaskState::GuiIdle(context);
        self.schedule_task(false)?;

        Ok(true)
    }

    // Worker의 명령어 실행량 제어
    #[cfg(windows)]
    pub(super) fn tick_gui_task_scheduler(&mut self) -> Result<(), String> {
        if self.active_task == 0 {
            return Ok(());
        }

        self.task_slice += 1;

        if self.task_slice < 256 {
            return Ok(());
        }

        self.task_slice = 0;

        // Await 실패가 아직 처리되지 않았다면 전환 금지
        if self.task_resume_error.is_some() {
            return Ok(());
        }

        if matches!(&self.tasks[0], TaskState::GuiIdle(_)) {
            let id = self.active_task;

            let context = self.take_execution();

            self.tasks[id] = TaskState::Ready(context);

            self.resume_gui_idle();
        } else {
            // 일반 Await 중에도 Windows 메시지 처리
            self.poll_gui_windows()?;
        }

        Ok(())
    }
}
