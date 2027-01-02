// Console output, positioning, colors, and keyboard statements.
use super::{Compiler, Op, Token};

impl Compiler {
    pub(super) fn list_statement(&mut self) -> Result<(), String> {
        let (start, end) = match self.peek() {
            // LIST
            Token::Eof | Token::Colon | Token::Else => (0, u32::MAX),

            // LIST -100
            Token::Minus => {
                self.advance();

                let end = self.target()?;
                (0, end)
            }

            // LIST 100 또는 LIST 100-200
            Token::Number(_) => {
                let start = self.target()?;

                if self.peek() == &Token::Minus {
                    self.advance();

                    if self.at_statement_end() {
                        // LIST 100-
                        (start, u32::MAX)
                    } else {
                        // LIST 100-200
                        let end = self.target()?;
                        (start, end)
                    }
                } else {
                    // LIST 100
                    (start, start)
                }
            }

            _ => {
                return Err("invalid LIST range".into());
            }
        };

        if start > end {
            return Err("invalid LIST range".into());
        }

        let first = self.chunk.constant(start as f64)?;
        let last = self.chunk.constant(end as f64)?;

        self.emit_arg(Op::Constant, first);
        self.emit_arg(Op::Constant, last);

        self.emit(Op::List);

        Ok(())
    }

    pub(super) fn print_using_statement(&mut self) -> Result<(), String> {
        use Token::*;

        self.expect(Using)?;
        // 출력 형식 문자열
        self.expression(1)?;
        self.expect(Semicolon)?;

        let mut argc = 0u32;
        let mut newline = true;

        loop {
            // 출력할 값
            self.expression(1)?;
            argc += 1;

            match self.peek() {
                Semicolon | Comma => {
                    self.advance();
                    if self.at_statement_end() {
                        newline = false;
                        break;
                    }
                }
                Eof | Colon | Else => {
                    break;
                }
                _ => {
                    return Err("expected PRINT USING separator".into());
                }
            }
        }

        let operand = (argc << 1) | (newline as u32);

        self.emit_arg(Op::PrintUsing, operand);

        Ok(())
    }

    pub(super) fn print_statement(&mut self) -> Result<(), String> {
        use Token::*;

        if self.peek() == &Token::Using {
            return self.print_using_statement();
        }

        if self.peek() == &Token::Hash {
            return self.file_print_statement(false);
        }

        // 단독 PRINT는 빈 줄 출력
        if self.at_statement_end() {
            self.emit(Op::PrintNewline);
            return Ok(());
        }

        loop {
            let formatting = match self.peek() {
                Tab | Spc => {
                    let token = self.advance();

                    self.expect(LParen)?;
                    self.expression(1)?;
                    self.expect(RParen)?;

                    let op = if token == Tab {
                        Op::PrintTab
                    } else {
                        Op::PrintSpc
                    };

                    self.emit(op);
                    true
                }

                _ => {
                    self.expression(1)?;
                    self.emit(Op::PrintSemi);
                    false
                }
            };

            match self.peek() {
                Comma => {
                    self.advance();
                    self.emit(Op::PrintZone);

                    if self.at_statement_end() {
                        return Ok(());
                    }
                }

                Semicolon => {
                    self.advance();

                    if self.at_statement_end() {
                        return Ok(());
                    }
                }

                Eof | Colon | Else => {
                    if !formatting {
                        self.emit(Op::PrintNewline);
                    }

                    return Ok(());
                }

                // PRINT "A" TAB(10) "B" 허용
                Tab | Spc => {}

                // TAB/SPC 뒤의 세미콜론 생략 허용
                _ if formatting => {}

                _ => {
                    return Err("expected PRINT separator".into());
                }
            }
        }
    }

    pub(super) fn locate_statement(&mut self) -> Result<(), String> {
        let mut mask = 0u32;

        for index in 0..3 {
            if self.at_statement_end() {
                break;
            }

            // 쉼표가 바로 나오면 해당 인자 생략
            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }

            if self.peek() == &Token::Comma {
                if index == 2 {
                    return Err("too many LOCATE arguments".into());
                }

                self.advance();
            } else {
                break;
            }
        }

        self.emit_arg(Op::Locate, mask);

        Ok(())
    }

    pub(super) fn color_statement(&mut self) -> Result<(), String> {
        let mut mask = 0u32;

        for index in 0..2 {
            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }

            if self.peek() == &Token::Comma {
                if index == 1 {
                    return Err("too many COLOR arguments".into());
                }

                self.advance();
            } else {
                break;
            }
        }

        self.emit_arg(Op::Color, mask);

        Ok(())
    }

    pub(super) fn key_number_expr(&mut self) -> Result<(), String> {
        self.expect(Token::LParen)?;
        self.expression(1)?;
        self.expect(Token::RParen)?;

        Ok(())
    }

    pub(super) fn key_statement(&mut self) -> Result<(), String> {
        // KEY ON / KEY OFF : 기능 키 표시
        if self.peek() == &Token::On || self.peek() == &Token::Off {
            let enabled = self.advance() == Token::On;
            self.emit_arg(Op::KeyDisplay, enabled as u32);
            return Ok(());
        }

        // KEY(번호) ON/OFF/STOP
        if self.peek() == &Token::LParen {
            self.key_number_expr()?;

            let op = match self.advance() {
                Token::On => Op::KeyOn,
                Token::Off => Op::KeyOff,
                Token::Stop => Op::KeyStop,

                other => {
                    return Err(format!("expected ON, OFF or STOP, got {other:?}"));
                }
            };
            self.emit(op);

            return Ok(());
        }

        // KEY 번호, 문자열
        self.expression(1)?;
        self.expect(Token::Comma)?;
        self.expression(1)?;
        self.emit(Op::KeyDefine);

        Ok(())
    }
}
