// Token cursor and bytecode emission.
use super::{modern, Compiler, Op, Token};

impl Compiler {
    pub(super) fn address(&self) -> Result<u32, String> {
        u32::try_from(self.chunk.code.len()).map_err(|_| "program too large".into())
    }

    pub(super) fn emit(&mut self, op: Op) {
        self.chunk.emit(op, self.line);
    }

    pub(super) fn emit_arg(&mut self, op: Op, arg: u32) -> usize {
        let (op, arg) = if (arg & modern::LOCAL_SLOT) != 0 {
            match op {
                Op::GetGlobal => (Op::GetLocal, arg & !modern::LOCAL_SLOT),
                Op::SetGlobal => (Op::SetLocal, arg & !modern::LOCAL_SLOT),
                _ => (op, arg),
            }
        } else {
            (op, arg)
        };

        self.chunk.emit_arg(op, arg, self.line)
    }

    pub(super) fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    pub(super) fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if token != Token::Eof {
            self.pos += 1;
        }
        token
    }

    pub(super) fn expect(&mut self, wanted: Token) -> Result<(), String> {
        let got = self.advance();
        if got == wanted {
            Ok(())
        } else {
            Err(format!("expected {wanted:?}, got {got:?}"))
        }
    }

    pub(super) fn at_statement_end(&self) -> bool {
        matches!(self.peek(), Token::Eof | Token::Colon | Token::Else)
    }
}
