// Statement dispatch and source statement metadata.
use super::{BasicType, Compiler, Op, StatementSpan, Token};

impl Compiler {
    pub(super) fn statement_list(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                Token::Eof | Token::Else => {
                    break;
                }

                // 콜론 건너뛰기
                Token::Colon => {
                    self.advance();
                }

                _ => {
                    self.statement()?;

                    if self.peek() == &Token::Colon {
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
        }

        Ok(())
    }

    pub(super) fn compile_line(&mut self) -> Result<(), String> {
        self.statement_list()?;
        self.expect(Token::Eof)?;
        Ok(())
    }

    pub(super) fn statement_body(&mut self) -> Result<(), String> {
        let token = self.advance();
        use Token::*;

        if self.modern.is_some() {
            match &token {
                Goto | Gosub | On | Resume => {
                    return Err("Use structured control flow or CALL".into());
                }
                If | Else | For | Next | While | Wend | Block | Sub | Function | End | Type
                | Struct | Class | Property | Event | Try | Catch | Finally | Module | Import => {
                    return Err("Structural statements must start on their own line".into());
                }
                Def if self.peek() != &Seg => {
                    return Err("Use FUNCTION instead of DEF FN".into());
                }
                DefInt | DefSng | DefDbl | DefStr => {
                    return Err("Use DIM ... AS instead".into());
                }
                Restore if !self.at_statement_end() => {
                    return Err("RESTORE cannot have a numbered target".into());
                }
                _ => {}
            }
        }

        match token {
            Eof => {
                return Ok(());
            }
            Let => match self.advance() {
                Ident(name) => self.assignment(name)?,
                other => {
                    return Err(format!("expected variable after LET, got {other:?}"));
                }
            },
            Ident(name) if self.modern.is_some() && name == "AWAIT" => {
                self.expression(12)?;
                self.emit(Op::AwaitTask);
                self.emit(Op::Discard);
            }
            Ident(name) if self.modern.is_some() && name == "GUIOPEN" => {
                self.expect(LParen)?;

                self.expression(1)?;
                self.expect(Comma)?;

                self.expression(1)?;
                self.expect(Comma)?;

                self.expression(1)?;

                self.expect(RParen)?;

                self.emit(Op::GuiOpen);
            }
            Ident(name) if self.modern.is_some() && name == "GUIRUN" => {
                self.expect(LParen)?;
                self.expect(RParen)?;

                self.emit(Op::GuiRun);
            }
            Ident(name) if self.modern.is_some() && name == "GUICLOSE" => {
                self.expect(LParen)?;
                self.expect(RParen)?;

                self.emit(Op::GuiClose);
            }
            Ident(name) if self.modern.is_some() && name == "GUIPOLL" => {
                self.expect(LParen)?;
                self.expect(RParen)?;

                self.emit(Op::GuiPoll);
            }
            Ident(name)
                if self.modern.is_some()
                    && matches!(
                        name.as_str(),
                        "GUIADDCONTROL"
                            | "GUISETTEXT"
                            | "GUISETCHECKED"
                            | "GUIADDITEM"
                            | "GUISELECTITEM"
                    ) =>
            {
                let (opcode, argc) = match name.as_str() {
                    "GUIADDCONTROL" => (Op::GuiAddControl, 7),
                    "GUISETTEXT" => (Op::GuiSetText, 2),
                    "GUISETCHECKED" => (Op::GuiSetChecked, 2),
                    "GUIADDITEM" => (Op::GuiAddItem, 2),
                    "GUISELECTITEM" => (Op::GuiSelectItem, 2),
                    _ => unreachable!(),
                };
                self.expect(LParen)?;
                for i in 0..argc {
                    if i > 0 {
                        self.expect(Comma)?;
                    }
                    self.expression(1)?;
                }
                self.expect(RParen)?;
                self.emit(opcode);
            }
            Ident(name) if self.modern.is_some() && name == "GUIADDHANDLER" => {
                self.modern_gui_handler(true)?;
            }
            Ident(name) if self.modern.is_some() && name == "GUIREMOVEHANDLER" => {
                self.modern_gui_handler(false)?;
            }
            Ident(name)
                if self.modern.is_some()
                    && matches!(
                        name.as_str(),
                        "GUISETPROGRESS" | "GUIADDMENUITEM" | "GUISTARTTIMER" | "GUISTOPTIMER"
                    ) =>
            {
                let (opcode, argc) = match name.as_str() {
                    "GUISETPROGRESS" => (Op::GuiSetProgress, 2),
                    "GUIADDMENUITEM" => (Op::GuiAddMenuItem, 3),
                    "GUISTARTTIMER" => (Op::GuiStartTimer, 2),
                    "GUISTOPTIMER" => (Op::GuiStopTimer, 1),
                    _ => unreachable!(),
                };
                self.expect(LParen)?;
                for i in 0..argc {
                    if i > 0 {
                        self.expect(Comma)?;
                    }
                    self.expression(1)?;
                }
                self.expect(RParen)?;
                self.emit(opcode);
            }
            Ident(name)
                if self.modern.is_some()
                    && matches!(
                        name.as_str(),
                        "GUIGRIDADDCOLUMN"
                            | "GUIGRIDADDROW"
                            | "GUIGRIDSETCELL"
                            | "GUIGRIDCLEAR"
                            | "GUITREEADDNODE"
                            | "GUITABADD"
                            | "GUITABATTACH"
                            | "GUITABSELECT"
                    ) =>
            {
                let (opcode, argc) = match name.as_str() {
                    "GUIGRIDADDCOLUMN" => (Op::GuiGridAddColumn, 3),
                    "GUIGRIDADDROW" => (Op::GuiGridAddRow, 2),
                    "GUIGRIDSETCELL" => (Op::GuiGridSetCell, 4),
                    "GUIGRIDCLEAR" => (Op::GuiGridClear, 1),
                    "GUITREEADDNODE" => (Op::GuiTreeAddNode, 4),
                    "GUITABADD" => (Op::GuiTabAdd, 2),
                    "GUITABATTACH" => (Op::GuiTabAttach, 3),
                    "GUITABSELECT" => (Op::GuiTabSelect, 2),
                    _ => unreachable!(),
                };
                self.expect(LParen)?;
                for i in 0..argc {
                    if i > 0 {
                        self.expect(Comma)?;
                    }
                    self.expression(1)?;
                }
                self.expect(RParen)?;
                self.emit(opcode);
            }
            Ident(name)
                if self.modern.is_some() && super::database::statement_spec(&name).is_some() =>
            {
                let call = super::database::statement_spec(&name).unwrap();
                self.compile_db_call(call)?;
            }
            Ident(name)
                if self.modern.is_some()
                    && super::multi_window::statement_spec(&name).is_some() =>
            {
                let spec = super::multi_window::statement_spec(&name).unwrap();
                self.compile_window_call(spec)?;
            }
            Ident(name) => self.assignment(name)?,
            Print => self.print_statement()?,
            Goto => {
                let target = self.target()?;
                self.jump_to_line(target);
            }
            If => self.if_statement()?,
            For => self.for_statement()?,
            Next => self.next_statement()?,
            While => self.while_statement()?,
            Wend => self.wend_statement()?,
            Locate => self.locate_statement()?,
            List => self.list_statement()?,
            Color => self.color_statement()?,
            Swap => self.swap_statement()?,
            Data => self.data_statement()?,
            Read => self.read_statement()?,
            Dim => self.dim_statement()?,
            On => self.on_statement()?,
            Resume => self.resume_statement()?,
            Restore => self.restore_statement()?,
            Key => self.key_statement()?,
            Option => self.option_statement()?,
            Def => {
                if self.peek() == &Token::Seg {
                    self.advance();
                    self.def_seg_statement()?;
                } else {
                    self.def_fn_statement()?;
                }
            }
            Window => self.window_statement()?,
            View => self.view_statement()?,
            DefInt => {
                self.def_type_statement(BasicType::Integer)?;
            }
            DefSng => {
                self.def_type_statement(BasicType::Single)?;
            }
            DefDbl => {
                self.def_type_statement(BasicType::Double)?;
            }
            DefStr => {
                self.def_type_statement(BasicType::Text)?;
            }
            Poke => self.poke_statement()?,
            Input => {
                let mut show_question = true;

                if self.peek() == &Token::Hash {
                    return self.file_input_statement(false);
                }

                // 안내 문자열이 있는 경우
                if let StringLit(prompt) = self.peek().clone() {
                    self.advance();

                    show_question = match self.advance() {
                        Semicolon => true,
                        Comma => false,

                        _ => {
                            return Err("expected ',' or ';' after prompt".into());
                        }
                    };

                    // 안내문 출력
                    let index = self.chunk.string_constant(prompt)?;

                    self.emit_arg(Op::StringConstant, index);
                    self.emit(Op::PrintSemi);
                }

                // 입력받을 변수
                let name = match self.advance() {
                    Ident(name) => name,
                    _ => {
                        return Err("expected variable after INPUT".into());
                    }
                };

                let kind = self.variable_type(&name);

                if kind.is_collection() || matches!(kind, BasicType::Closure | BasicType::Task) {
                    return Err("INPUT requires a scalar variable".into());
                }

                let is_boolean = kind == BasicType::Boolean;
                let is_string = kind == BasicType::Text || is_boolean;

                let (store, slot) = self.lvalue(name)?;

                let op = match (is_string, show_question) {
                    (false, true) => Op::Input,
                    (true, true) => Op::InputString,
                    (false, false) => Op::InputRaw,
                    (true, false) => Op::InputStringRaw,
                };

                self.emit(op);

                if is_boolean {
                    self.emit(Op::ParseBoolean);
                }

                self.emit_arg(store, slot);
            }
            Gosub => {
                let target = self.target()?;

                self.emit_line_target(Op::Gosub, target);
            }
            Return => {
                if self.modern.is_some() {
                    self.modern_return()?;
                } else {
                    self.emit(Op::Return);
                }
            }
            Randomize => {
                self.randomize_statement()?;
            }
            Error => {
                self.expression(1)?;

                self.emit(Op::RaiseError);
            }
            Width => {
                self.expression(1)?;

                self.emit(Op::Width);
            }
            Palette => self.palette_statement()?,
            Draw => {
                self.expression(1)?;
                self.emit(Op::Draw);
            }
            Screen => self.screen_statement()?,
            Pset => self.pixel_statement(Op::Pset)?,
            Preset => self.pixel_statement(Op::Preset)?,
            Line => {
                if self.peek() == &Token::Input {
                    self.advance();
                    self.file_input_statement(true)?;
                } else {
                    self.line_statement()?;
                }
            }
            Open => self.open_statement()?,
            Close => self.close_statement()?,
            Write => self.file_print_statement(true)?,
            Kill => {
                self.expression(1)?;

                self.emit(Op::KillFile);
            }
            Name => {
                self.expression(1)?;

                self.expect(Token::As)?;

                self.expression(1)?;

                self.emit(Op::RenameFile);
            }
            Files => {
                if self.at_statement_end() {
                    let index = self.chunk.string_constant("*".to_string())?;

                    self.emit_arg(Op::StringConstant, index);
                } else {
                    self.expression(1)?;
                }

                self.emit(Op::FilesList);
            }
            Circle => self.circle_statement()?,
            Paint => self.paint_statement()?,
            Pcopy => self.pcopy_statement()?,
            Get => self.get_sprite_statement()?,
            Put => self.put_sprite_statement()?,
            Stop => self.emit(Op::Stop),
            Cls => self.emit(Op::Cls),
            Tron => self.emit(Op::Tron),
            Troff => self.emit(Op::Troff),
            End => self.emit(Op::Halt),
            Beep => self.emit(Op::Beep),
            System => self.emit(Op::System),
            Play => self.play_statement()?,
            Sound => self.sound_statement()?,
            Call if self.modern.is_some() => {
                self.modern_call_statement()?;
            }
            Const if self.modern.is_some() => {
                self.modern_const()?;
            }
            AddHandler if self.modern.is_some() => {
                self.modern_event_handler(true)?;
            }
            RemoveHandler if self.modern.is_some() => {
                self.modern_event_handler(false)?;
            }
            RaiseEvent if self.modern.is_some() => {
                self.modern_raise_event()?;
            }
            Throw if self.modern.is_some() => {
                self.modern_throw()?;
            }
            other => {
                return Err(format!("expected statement, got {other:?}"));
            }
        }
        if !self.at_statement_end() {
            return Err(format!(
                "expected statement separator, got {:?}",
                self.peek()
            ));
        }

        Ok(())
    }

    pub(super) fn statement(&mut self) -> Result<(), String> {
        let start = self.chunk.code.len();

        self.statement_body()?;

        let end = self.chunk.code.len();

        // DATA처럼 바이트코드가 없는 문장은 제외
        if end > start {
            self.chunk.statements.push(StatementSpan { start, end });
        }

        Ok(())
    }
}
