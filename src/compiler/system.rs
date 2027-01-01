// Memory, clock seeding and sound-related statements.
use super::{Compiler, Op, Token};

impl Compiler {
    pub(super) fn randomize_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            // 인자가 없으면 시스템 시간 사용
            self.emit_arg(Op::Randomize, 0);
        } else {
            self.expression(1)?;

            self.emit_arg(Op::Randomize, 1);
        }

        Ok(())
    }

    pub(super) fn poke_statement(&mut self) -> Result<(), String> {
        // 메모리 주소
        self.expression(1)?;

        self.expect(Token::Comma)?;

        // 저장할 값
        self.expression(1)?;

        self.emit(Op::Poke);

        Ok(())
    }

    pub(super) fn def_seg_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit_arg(Op::DefSeg, 0);

            return Ok(());
        }

        self.expect(Token::Eq)?;

        self.expression(1)?;

        self.emit_arg(Op::DefSeg, 1);

        Ok(())
    }

    pub(super) fn play_statement(&mut self) -> Result<(), String> {
        self.expression(1)?;
        self.emit(Op::PlayMusic);

        Ok(())
    }

    pub(super) fn sound_statement(&mut self) -> Result<(), String> {
        // 주파수
        self.expression(1)?;
        self.expect(Token::Comma)?;
        // 재생 시간
        self.expression(1)?;
        self.emit(Op::Sound);

        Ok(())
    }
}
