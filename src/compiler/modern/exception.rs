use super::{BasicType, Binding, Compiler, Op, ScopeBlock, Token, TryPhase};

use crate::chunk::TryRegion;

impl Compiler {
    pub(super) fn modern_begin_try(&mut self) -> Result<(), String> {
        self.expect(Token::Eof)?;

        let region =
            u32::try_from(self.chunk.try_regions.len()).map_err(|_| "Too many TRY regions")?;

        self.chunk.try_regions.push(TryRegion::default());
        self.emit_arg(Op::EnterTry, region);
        self.push_block(ScopeBlock::Try {
            region,
            phase: TryPhase::Body,
        });

        Ok(())
    }

    pub(super) fn modern_begin_catch(&mut self) -> Result<(), String> {
        let ScopeBlock::Try {
            region,
            phase: TryPhase::Body,
        } = self.pop_block()?
        else {
            return Err("CATCH must follow a TRY body".into());
        };

        self.emit(Op::LeaveTry);

        let address = self.address()?;

        self.chunk.try_regions[region as usize].catch_ip = Some(address);
        self.push_block(ScopeBlock::Try {
            region,
            phase: TryPhase::Catch,
        });

        // 선택적인 Catch 변수 선언
        if self.peek() != &Token::Eof {
            let Token::Ident(name) = self.advance() else {
                return Err("Expected CATCH variable".into());
            };

            self.check_declaration(&name)?;

            let kind = if self.peek() == &Token::As {
                self.parse_type(&name)?
            } else {
                BasicType::Text
            };

            if kind != BasicType::Text
                || BasicType::from_name(&name).is_some_and(|t| t != BasicType::Text)
            {
                return Err("CATCH variable must be STRING".into());
            }

            let slot = self.allocate_scalar(&name, BasicType::Text)?;

            self.insert_binding(
                &name,
                Binding {
                    slot,
                    kind: BasicType::Text,
                    array: false,
                    read_only: true,
                },
            );

            self.emit(Op::GetException);
            self.emit_arg(Op::SetGlobal, slot);
        }

        self.expect(Token::Eof)?;

        Ok(())
    }

    pub(super) fn modern_begin_finally(&mut self) -> Result<(), String> {
        self.expect(Token::Eof)?;

        let ScopeBlock::Try { region, phase } = self.pop_block()? else {
            return Err("FINALLY must follow TRY or CATCH".into());
        };

        if phase == TryPhase::Finally {
            return Err("Duplicate FINALLY".into());
        }

        self.emit(Op::LeaveTry);

        let address = self.address()?;

        self.chunk.try_regions[region as usize].finally_ip = Some(address);
        self.push_block(ScopeBlock::Try {
            region,
            phase: TryPhase::Finally,
        });

        Ok(())
    }

    pub(super) fn modern_end_try(&mut self) -> Result<(), String> {
        self.expect(Token::Eof)?;

        let ScopeBlock::Try { region, phase } = self.pop_block()? else {
            return Err("END TRY without matching TRY".into());
        };

        if phase == TryPhase::Body {
            return Err("TRY requires CATCH or FINALLY".into());
        }

        if phase == TryPhase::Finally {
            self.emit(Op::EndFinally);
        } else {
            self.emit(Op::LeaveTry);
        }

        let address = self.address()?;

        self.chunk.try_regions[region as usize].end_ip = address;

        Ok(())
    }

    pub(in crate::compiler) fn modern_throw(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            return Err("THROW requires a STRING expression".into());
        }

        self.expression(1)?;

        self.emit(Op::Throw);

        Ok(())
    }
}
