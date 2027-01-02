// Execution loop and exhaustive opcode dispatch.
use super::{io, BufRead, ExceptionRecord, Op, Vm, VmStatus, Write};

impl Vm {
    pub fn run(&mut self, out: &mut impl Write) -> Result<(), String> {
        let stdin = io::stdin();

        self.run_with_input(&mut stdin.lock(), out)
    }

    pub fn run_with_input(
        &mut self,
        input: &mut impl BufRead,
        out: &mut impl Write,
    ) -> Result<(), String> {
        self.run_until_stop(input, out)?;
        Ok(())
    }

    pub fn run_until_stop(
        &mut self,
        input: &mut impl BufRead,
        out: &mut impl Write,
    ) -> Result<VmStatus, String> {
        let result = self.run_loop(input, out);

        // 종료, 중단, 오류 발생 시 복구
        let cleanup = self.leave_raw_mode();

        match result {
            Ok(status) => {
                cleanup?;
                Ok(status)
            }

            Err(error) => Err(error),
        }
    }

    pub fn run_loop(
        &mut self,
        input: &mut impl BufRead,
        out: &mut impl Write,
    ) -> Result<VmStatus, String> {
        self.instruction_starts.as_ref().map_err(|e| e.clone())?;

        loop {
            #[cfg(windows)]
            self.tick_gui_task_scheduler()?;

            if let Some(graphics) = self.graphics.as_mut() {
                graphics.tick()?;
            }

            if self.stack.is_empty() && self.fn_stack.is_empty() {
                let is_statement_start = self
                    .chunk
                    .statements
                    .binary_search_by_key(&self.ip, |statement| statement.start)
                    .is_ok();

                if is_statement_start {
                    self.poll_key_traps()?;
                }
            }

            if self.debugger.is_some() && self.task_resume_error.is_none() {
                self.debug_before(self.ip, false)?;
            }
            let resumed_error = self.task_resume_error.take();
            let is_resumed_failure = resumed_error.is_some();
            let offset = resumed_error
                .as_ref()
                .map(|(offset, _)| *offset)
                .unwrap_or(self.ip);

            if self.trace_enabled {
                if let Some(&line) = self.chunk.lines.get(offset) {
                    let is_line_start =
                        offset == 0 || self.chunk.lines.get(offset - 1).copied() != Some(line);

                    let is_implicit_halt = self.chunk.decode_at(offset).is_ok_and(|instruction| {
                        instruction.op == Op::Halt && instruction.next == self.chunk.code.len()
                    });

                    if is_line_start && !is_implicit_halt {
                        self.write_text(out, &format!("[{line}]"))?;

                        out.flush().map_err(|e| e.to_string())?;
                    }
                }
            }

            let stack_depth = self.stack.len();

            // step은 반복당 반드시 한 번만 호출
            let step_result = if let Some((_, message)) = resumed_error {
                Err(message)
            } else {
                self.step(input, out)
            };

            let status = match step_result {
                Ok(status) => status,

                Err(e) => {
                    let mut e = e;
                    let mut offset = offset;

                    if self.chunk.modern {
                        let propagated = self.propagating_exception.take();

                        let explicit_throw = self
                            .chunk
                            .decode_at(offset)
                            .is_ok_and(|instruction| instruction.op == Op::Throw);

                        let catchable = e != "Interrupted"
                            || explicit_throw
                            || propagated.is_some()
                            || is_resumed_failure;

                        if catchable {
                            let exception =
                                propagated.unwrap_or(ExceptionRecord { message: e, offset });

                            self.last_error_code = crate::builtins::error_code(&exception.message);
                            self.last_error_line =
                                self.chunk.lines.get(exception.offset).copied().unwrap_or(0);

                            match self.dispatch_exception(exception)? {
                                None => {
                                    continue;
                                }

                                Some(unhandled) => {
                                    e = unhandled.message;
                                    offset = unhandled.offset;
                                }
                            }
                        }

                        self.try_stack.clear();

                        if self.active_task != 0 && catchable {
                            self.complete_task(Err(e))?;

                            continue;
                        }
                    }

                    // 이하 기존 오류 처리 코드 유지
                    let offset = self
                        .fn_stack
                        .first()
                        .filter(|frame| !frame.modern)
                        .map(|frame| frame.call_site)
                        .unwrap_or(offset);

                    self.fn_stack.clear();

                    let opcode = self
                        .chunk
                        .decode_at(offset)
                        .ok()
                        .map(|instruction| instruction.op);

                    if e != "Interrupted" {
                        self.last_error_code = crate::builtins::error_code(&e);

                        self.last_error_line = self.chunk.lines.get(offset).copied().unwrap_or(0);
                    }

                    if let Some(handler) = self.error_handler {
                        // 오류 처리 루틴에서 발생한 오류는
                        // 다시 처리하지 않음
                        if self.error_frame.is_none()
                            && e != "Interrupted"
                            && opcode.is_some()
                            && offset < self.chunk.lines.len()
                        {
                            let frame = self.make_error_frame(offset, e.clone());

                            self.stack.clear();

                            self.error_frame = Some(frame);

                            self.jump(handler)?;

                            continue;
                        }
                    }

                    let line = self.chunk.lines.get(offset).copied().unwrap_or(0);

                    return Err(format!(
                        "line {line} (byte {offset}, \
                        opcode {opcode:?}, \
                        stack depth {stack_depth}): {e}"
                    ));
                }
            };

            if self.active_task != 0 && status != VmStatus::Running {
                self.complete_task(Err("STOP/END/SYSTEM is not allowed in an async task".into()))?;

                continue;
            }

            match status {
                VmStatus::Running => {}

                VmStatus::Stopped => {
                    self.leave_raw_mode()?;

                    let line = self.chunk.lines.get(offset).copied().unwrap_or(0);

                    writeln!(out, "Break in {line}").map_err(|e| e.to_string())?;

                    self.print_col = 0;

                    self.screen_row = (self.screen_row + 1).min(25);

                    return Ok(VmStatus::Stopped);
                }

                VmStatus::Halted => {
                    self.db.shutdown();
                    self.close_all_gui_windows()?;
                    self.files.close_all()?;

                    if self.graphics.is_some() {
                        self.leave_raw_mode()?;
                        out.flush().map_err(|e| e.to_string())?;

                        if let Some(graphics) = self.graphics.as_mut() {
                            graphics.wait_until_closed()?;
                        }

                        self.graphics = None;
                    }

                    return Ok(VmStatus::Halted);
                }

                VmStatus::SystemExit => {
                    self.db.shutdown();
                    self.close_all_gui_windows()?;

                    self.files.close_all()?;
                    self.leave_raw_mode()?;
                    self.graphics = None;

                    out.flush().map_err(|e| e.to_string())?;

                    return Ok(VmStatus::SystemExit);
                }
            }
        }
    }

    pub(super) fn step(
        &mut self,
        input: &mut impl BufRead,
        out: &mut impl Write,
    ) -> Result<VmStatus, String> {
        use Op::*;

        let starts = self.instruction_starts.as_ref().map_err(|e| e.clone())?;

        if !starts.get(self.ip).copied().unwrap_or(false) {
            return Err("instruction pointer is not an instruction boundary".into());
        }

        // 명령어 시작 주소 저장
        self.instruction_start = self.ip;

        // 가변 길이 명령어 읽기
        let instruction = self.chunk.decode_at(self.instruction_start)?;

        // 기존 arg() 함수를 유지하기 위해
        // IP를 Operand 시작 주소에 위치시킴
        self.ip = instruction.operand_offset;

        let opcode = instruction.op;
        match opcode {
            Constant | StringConstant | GetGlobal | SetGlobal | BoolConstant | ParseBoolean =>
                self.execute_stack(opcode),
            | Neg
            | And
            | Or
            | Xor
            | Eqv
            | Imp
            | Not
            | Pow
            | Mod
            | IntDiv
            | Add
            | Sub
            | Mul
            | Div
            | Eq
            | Ne
            | Lt
            | Le
            | Gt
            | Ge => self.execute_arithmetic(opcode),
            | Print
            | PrintComma
            | PrintSemi
            | PrintTab
            | PrintSpc
            | PrintNewline
            | PrintUsing
            | PrintZone
            | List
            | Input
            | InputString
            | InputRaw
            | InputStringRaw
            | PrintString
            | Locate
            | Cls
            | Color => {
                self.execute_console(opcode, input, out)
            }
            | Jump
            | JumpIfFalse
            | ForCheck
            | Tron
            | Troff
            | OnGoto
            | OnGosub
            | Gosub
            | Return
            | Stop
            | Halt
            | System => self.execute_control_flow(opcode),
            ReadData | DimArray | GetArray | SetArray | RestoreData => {
                self.execute_arrays_data(opcode)
            }
            | InkeyString
            | InputDollar
            | OnKeyGosub
            | ClearKeyHandler
            | KeyOn
            | KeyOff
            | KeyStop
            | KeyDefine
            | KeyDisplay => self.execute_keyboard(opcode, out),
            SetErrorHandler | ClearErrorHandler | Resume | ResumeNext | ResumeAt | RaiseError =>
                self.execute_errors(opcode),
            CallString | CallBuiltin | Randomize => self.execute_functions(opcode),
            DefineFn | CallUser | GetLocal | SetLocal | ReturnFn => self.execute_call_frame(opcode),
            | Screen
            | Pset
            | Preset
            | Point
            | Line
            | Circle
            | Paint
            | Pcopy
            | ScreenChar
            | Draw
            | Width
            | Palette
            | GetSprite
            | PutSprite
            | MapCoord
            | SetView
            | SetWindow
            | PointCoord => self.execute_graphics(opcode),
            | OpenFile
            | CloseFile
            | CloseAll
            | FileWrite
            | FileFinish
            | FileRead
            | KillFile
            | RenameFile
            | FilesList => self.execute_file(opcode, out),
            Poke | DefSeg => self.execute_memory(opcode),
            Beep | SetTime | PlayMusic | Sound => self.execute_system(opcode, out),
            NewRecord | GetField | SetFieldPath | NewObject | NullObject =>
                self.execute_record(opcode),
            AddHandler | RemoveHandler | RaiseEvent => self.execute_event(opcode),
            EnterTry | LeaveTry | EndFinally | Throw | GetException => {
                self.execute_exception(opcode)
            }
            | NewCollection
            | NullCollection
            | ListAdd
            | DictionaryAdd
            | CollectionGet
            | CollectionSet
            | CollectionRemove
            | CollectionCount
            | CollectionClear
            | ListContains
            | DictionaryContainsKey
            | ListInsert => self.execute_collection(opcode),
            MakeClosure | CallClosure | NullClosure => self.execute_closure(opcode),
            | SpawnTask
            | AwaitTask
            | DelayTask
            | NullTask
            | Discard
            | TaskIsDone
            | TaskHasFailed
            | TaskStatus => {
                self.execute_task(opcode)
            }
            | GuiOpen
            | GuiRun
            | GuiClose
            | GuiPoll
            | GuiIsOpen
            // Basic Components
            | GuiAddControl
            | GuiSetText
            | GuiGetText
            | GuiSetChecked
            | GuiIsChecked
            | GuiAddItem
            | GuiSelectItem
            | GuiSelectedIndex
            // GUI Events
            | GuiAddHandler
            | GuiRemoveHandler
            // Extended GUI
            | GuiSetProgress
            | GuiGetProgress
            | GuiAddMenuItem
            | GuiStartTimer
            | GuiStopTimer
            | GuiMessageBox
            // File Dialog
            | GuiOpenFileDialog
            | GuiSaveFileDialog
            // DataGrid
            | GuiGridAddColumn
            | GuiGridAddRow
            | GuiGridSetCell
            | GuiGridGetCell
            | GuiGridSelectedRow
            | GuiGridRowCount
            | GuiGridClear
            // TreeView
            | GuiTreeAddNode
            | GuiTreeSelectedNode
            // TabControl
            | GuiTabAdd
            | GuiTabAttach
            | GuiTabSelect
            | GuiTabSelectedIndex => {
                self.execute_gui(opcode)
            }
            | GuiWindowOpen
            | GuiWindowSelect
            | GuiWindowClose
            | GuiWindowIsOpen
            | GuiCurrentWindow
            | GuiWindowCount
            | GuiWindowCloseAll
            | GuiEventWindow
            | GuiEventControl
            | GuiWindowSetTitle
            | GuiWindowMove
            | GuiWindowVisible
            | GuiWindowFocus => {
                self.execute_multi_window(opcode)
            }
            | GuiControlAnchor
            | GuiControlDock
            | GuiControlMove
            | GuiControlSetEnabled
            | GuiControlIsEnabled
            | GuiControlSetVisible
            | GuiControlIsVisible
            | GuiControlFocus
            | GuiControlX
            | GuiControlY
            | GuiControlWidth
            | GuiControlHeight
            | GuiClientWidth
            | GuiClientHeight
            | GuiLayoutRefresh => {
                self.execute_layout(opcode)
            }
            | DbOpen
            | DbClose
            | DbExecute
            | DbQuery
            | DbRowCount
            | DbColumnCount
            | DbColumnName
            | DbGet
            | DbIsNull
            | DbAffectedRows
            | DbBegin
            | DbCommit
            | DbRollback
            | DbGridQuery => {
                self.execute_database(opcode)
            }
            Nop => { Ok(VmStatus::Running) }
            PushInt => { self.execute_stack(opcode) }
            | GuiToolbarAddButton
            | GuiToolbarSetEnabled
            | GuiStatusParts
            | GuiStatusSetText
            | GuiStatusGetText
            | GuiDateSet
            | GuiDateGet
            | GuiDateSetFormat
            | GuiContextAddItem
            | GuiContextShow
            | GuiContextClear
            | GuiImageLoad
            | GuiImageClear
            | GuiWindowModal
            | GuiWindowEndModal
            | GuiWindowModalResult => {
                self.execute_extra_gui(opcode)
            }
            | GuiAddChild
            | GuiRemoveControl
            | GuiControlExists
            | GuiControlParent
            | GuiScrollRange
            | GuiScrollSet
            | GuiScrollGet
            | GuiEditSelect
            | GuiEditAction
            | GuiRichFormat
            | GuiRichBackColor => {
                self.execute_container_gui(opcode)
            }
            | GuiEventX
            | GuiEventY
            | GuiEventButton
            | GuiEventButtons
            | GuiEventKey
            | GuiEventScreenX
            | GuiEventScreenY
            | GuiCanvasClear
            | GuiCanvasLine
            | GuiCanvasRect
            | GuiCanvasEllipse
            | GuiCanvasText
            | GuiSplitterBind
            | GuiControlFont => {
                self.execute_designer_gui(opcode)
            }
            | StudioReadSource
            | StudioWriteSource
            | StudioCheckFile
            | StudioRunFile
            | GuiBasicHighlight
            | GuiEditorPosition => {
                self.execute_studio(opcode)
            }
            | StudioPath
            | StudioPathName
            | StudioProjectFiles
            | GuiTabReset
            | GuiListReset
            | GuiEditorFind
            | GuiEditorReplaceAll
            | GuiEditorIndent
            | GuiEditorLockClose => {
                self.execute_studio_project(opcode)
            }
            StudioCheckDiagnostics | GuiEditorGutter | GuiEditorGotoLine | GuiEditorLineCount => {
                self.execute_studio_diagnostics(opcode)
            }
            GuiEditorSuggest | GuiEditorComplete | GuiEditorOutline => {
                self.execute_studio_intellisense(opcode)
            }
            StudioDebugStart | StudioDebugCommand | StudioDebugPoll | StudioDebugStop
            | GuiEditorCurrentLine => self.execute_studio_debugger(opcode),
            GuiComponentDefine
            | GuiComponentAdd
            | GuiComponentLayout
            | GuiComponentOptions
            | GuiComponentItem
            | GuiComponentColumn
            | GuiComponentValue
            | GuiComponentSave
            | GuiComponentLoad
            | GuiComponentDrop
            | GuiComponentMount
            | GuiComponentId
            | GuiComponentWidth
            | GuiComponentHeight
            | GuiComponentDescribe => self.execute_components(opcode),
            StudioBuildExe | StudioInspectExe => self.execute_studio_build(opcode),
        }
    }
}
