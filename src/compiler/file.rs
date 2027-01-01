// File I/O statement compilation.
use super::{Compiler, Op, Token, BasicType};

impl Compiler {
    pub(super) fn open_statement(&mut self) -> Result<(), String> {
        self.expression(1)?;

        // 예전 방식: OPEN "I", #1, "DATA.TXT"
        if self.peek() == &Token::Comma {
            self.advance();

            if self.peek() == &Token::Hash {
                self.advance();
            }

            self.expression(1)?;

            self.expect(Token::Comma)?;

            self.expression(1)?;

            self.emit_arg(Op::OpenFile, 3);

            return Ok(());
        }

        // OPEN "DATA.TXT" FOR INPUT AS #1
        self.expect(Token::For)?;

        let mode = match self.advance() {
            Token::Input => 0,
            Token::Output => 1,
            Token::Append => 2,

            other => {
                return Err(format!("invalid OPEN mode: {other:?}"));
            }
        };

        self.expect(Token::As)?;

        if self.peek() == &Token::Hash {
            self.advance();
        }

        self.expression(1)?;

        self.emit_arg(Op::OpenFile, mode);

        Ok(())
    }

    pub(super) fn close_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit(Op::CloseAll);

            return Ok(());
        }

        loop {
            if self.peek() == &Token::Hash {
                self.advance();
            }

            self.expression(1)?;

            self.emit(Op::CloseFile);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    pub(super) fn file_print_statement(&mut self, csv: bool) -> Result<(), String> {
        self.expect(Token::Hash)?;

        // 파일 번호
        self.expression(1)?;

        if self.at_statement_end() {
            self.emit_arg(Op::FileFinish, 1);

            return Ok(());
        }

        self.expect(Token::Comma)?;

        if self.at_statement_end() {
            self.emit_arg(Op::FileFinish, 1);

            return Ok(());
        }

        loop {
            if !csv && matches!(self.peek(), Token::Tab | Token::Spc) {
                let token = self.advance();

                self.expect(Token::LParen)?;

                self.expression(1)?;

                self.expect(Token::RParen)?;

                let mode = if token == Token::Tab { 4 } else { 5 };

                self.emit_arg(Op::FileWrite, mode);
            } else {
                self.expression(1)?;

                let mode = if csv { 2 } else { 0 };

                self.emit_arg(Op::FileWrite, mode);
            }

            match self.peek() {
                Token::Comma => {
                    self.advance();

                    let mode = if csv { 3 } else { 1 };

                    self.emit_arg(Op::FileWrite, mode);

                    if self.at_statement_end() {
                        if csv {
                            return Err("expected WRITE value".into());
                        }

                        self.emit_arg(Op::FileFinish, 0);

                        break;
                    }
                }

                Token::Semicolon if !csv => {
                    self.advance();

                    if self.at_statement_end() {
                        self.emit_arg(Op::FileFinish, 0);

                        break;
                    }
                }

                _ if self.at_statement_end() => {
                    self.emit_arg(Op::FileFinish, 1);

                    break;
                }

                _ => {
                    return Err("expected file PRINT separator".into());
                }
            }
        }

        Ok(())
    }

    pub(super) fn file_input_statement(&mut self, whole_line: bool) -> Result<(), String> {
        self.expect(Token::Hash)?;

        // 파일 번호
        self.expression(1)?;

        self.expect(Token::Comma)?;

        loop {
            let name = match self.advance() {
                Token::Ident(name) => name,

                other => {
                    return Err(format!("expected variable, got {other:?}"));
                }
            };

            let kind = self.variable_type(&name);
            let is_string = kind == BasicType::Text;
            let is_boolean = kind == BasicType::Boolean;

            if whole_line && !is_string {
                return Err("LINE INPUT requires string variable".into());
            }

            let (store, slot) = self.lvalue(name)?;

            let mut flags = 0u32;

            if is_string {
                flags |= 1;
            }

            if store == Op::SetArray {
                flags |= 2;
            }

            if whole_line {
                flags |= 4;
            }

            self.emit_arg(Op::FileRead, flags);

            if is_boolean {
                self.emit(Op::ParseBoolean);
            }

            // 기존 변수/배열 저장 Opcode 재사용
            self.emit_arg(store, slot);

            if whole_line || self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        if !self.at_statement_end() {
            return Err("expected end of file INPUT".into());
        }

        // 스택에 유지했던 파일 번호 제거
        self.emit_arg(Op::FileFinish, 0);

        Ok(())
    }
}
