// DATA, READ, and RESTORE compilation.
use super::{Compiler, Op, Token, Value, Fixup};

impl Compiler {
    pub(super) fn data_statement(&mut self) -> Result<(), String> {
        loop {
            let value = match self.advance() {
                Token::Number(n) => { Value::Number(n) }
                Token::StringLit(s) => { Value::Text(s) }
                Token::Minus => {
                    match self.advance() {
                        Token::Number(n) => { Value::Number(-n) }

                        _ => {
                            return Err("expected number after '-'".into());
                        }
                    }
                }
                Token::Plus => {
                    match self.advance() {
                        Token::Number(n) => { Value::Number(n) }

                        _ => {
                            return Err("expected number after '+'".into());
                        }
                    }
                }
                Token::True if self.modern.is_some() => { Value::Boolean(true) }
                Token::False if self.modern.is_some() => { Value::Boolean(false) }
                _ => {
                    return Err("expected DATA value".into());
                }
            };

            self.chunk.data.push(value);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    pub(super) fn read_statement(&mut self) -> Result<(), String> {
        loop {
            let name = match self.advance() {
                Token::Ident(name) => name,

                _ => {
                    return Err("expected variable after READ".into());
                }
            };

            let (store, slot) = self.lvalue(name)?;

            self.emit(Op::ReadData);
            self.emit_arg(store, slot);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    pub(super) fn restore_statement(&mut self) -> Result<(), String> {
        // RESTORE
        if self.at_statement_end() {
            self.emit_arg(Op::RestoreData, 0);

            return Ok(());
        }

        // RESTORE 8000
        let target = self.target()?;

        let operand = self.emit_arg(Op::RestoreData, 0);

        self.restore_fixups.push(Fixup {
            operand,
            target,
            line: self.line,
        });

        Ok(())
    }
}
