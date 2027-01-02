use super::{Compiler, HashMap, Op, ScopeBlock, StatementSpan, Token};

impl Compiler {
    pub(super) fn push_block(&mut self, block: ScopeBlock) {
        let m = self.modern.as_mut().unwrap();

        m.blocks.push(block);

        // 새로운 Lexical Scope 진입
        m.scopes.push(HashMap::new());
    }

    pub(super) fn pop_block(&mut self) -> Result<ScopeBlock, String> {
        let m = self.modern.as_mut().unwrap();

        let block = m.blocks.pop().ok_or("Unexpected block terminator")?;

        // 현재 스코프 제거
        m.scopes.pop();

        Ok(block)
    }

    pub(super) fn modern_line(&mut self) -> Result<(), String> {
        let m = self.modern.as_ref().unwrap();

        if m.class.is_some() && m.active.is_none() {
            return self.modern_class_line();
        }

        if m.record.is_some() {
            return self.modern_record_line();
        }

        let start = self.chunk.code.len();

        use Token::*;

        match self.peek().clone() {
            Module => {
                self.advance();
                self.begin_module()?;
            }

            Type | Struct => {
                let is_struct = self.advance() == Struct;
                self.begin_record(is_struct)?;
            }
            If => {
                self.advance();
                self.expression(1)?;
                self.expect(Then)?;
                self.expect(Eof)?;

                let false_patch = self.emit_arg(Op::JumpIfFalse, 0);

                self.push_block(ScopeBlock::If {
                    false_patch,
                    end_patch: None,
                });
            }

            Else => {
                self.advance();
                self.expect(Eof)?;

                let ScopeBlock::If {
                    false_patch,
                    end_patch: None,
                } = self.pop_block()?
                else {
                    return Err("ELSE without matching IF".into());
                };

                let end_patch = self.emit_arg(Op::Jump, 0);

                let address = self.address()?;

                self.chunk.patch(false_patch, address);

                self.push_block(ScopeBlock::If {
                    false_patch,
                    end_patch: Some(end_patch),
                });
            }

            For => {
                self.advance();

                self.for_statement()?;
                self.expect(Eof)?;

                self.push_block(ScopeBlock::For);
            }

            Next => {
                self.advance();

                if !matches!(self.pop_block()?, ScopeBlock::For) {
                    return Err("NEXT without matching FOR".into());
                }

                let name = match self.peek().clone() {
                    Ident(name) => {
                        self.advance();
                        Some(name)
                    }
                    Eof => None,
                    _ => {
                        return Err("expected NEXT or NEXT variable".into());
                    }
                };

                self.expect(Eof)?;
                self.close_for(name)?;
            }

            While => {
                self.advance();

                self.while_statement()?;
                self.expect(Eof)?;

                self.push_block(ScopeBlock::While);
            }

            Wend => {
                self.advance();
                self.expect(Eof)?;

                if !matches!(self.pop_block()?, ScopeBlock::While) {
                    return Err("WEND without matching WHILE".into());
                }

                self.wend_statement()?;
            }

            Block => {
                self.advance();
                self.expect(Eof)?;

                self.push_block(ScopeBlock::Plain);
            }

            Sub | Function => {
                let returns_value = self.advance() == Function;

                self.begin_procedure(returns_value)?;
            }

            End => {
                self.advance();

                match self.advance() {
                    If => {
                        self.expect(Eof)?;

                        let ScopeBlock::If {
                            false_patch,
                            end_patch,
                        } = self.pop_block()?
                        else {
                            return Err("END IF without IF".into());
                        };

                        let address = self.address()?;

                        self.chunk.patch(end_patch.unwrap_or(false_patch), address);
                    }

                    Block => {
                        self.expect(Eof)?;

                        if !matches!(self.pop_block()?, ScopeBlock::Plain) {
                            return Err("END BLOCK without BLOCK".into());
                        }
                    }

                    Module => self.end_module()?,

                    Sub => {
                        self.end_procedure(false)?;
                    }

                    Function => {
                        self.end_procedure(true)?;
                    }

                    Eof => {
                        if self.modern.as_ref().unwrap().current_module.is_some() {
                            return Err("bare END is not allowed inside MODULE".into());
                        }
                        self.emit(Op::Halt);
                    }

                    Try => self.modern_end_try()?,

                    other => {
                        return Err(format!("Unexpected token after END: {other:?}"));
                    }
                }
            }

            Class => {
                self.advance();
                self.begin_class()?;
            }

            Try => {
                self.advance();
                self.modern_begin_try()?;
            }

            Catch => {
                self.advance();
                self.modern_begin_catch()?;
            }

            Finally => {
                self.advance();
                self.modern_begin_finally()?;
            }

            // 기존 BASIC 명령어 처리기 재활용
            _ => {
                return self.compile_line();
            }
        }

        let end = self.chunk.code.len();

        if start < end {
            self.chunk.statements.push(StatementSpan { start, end });
        }

        Ok(())
    }
}
