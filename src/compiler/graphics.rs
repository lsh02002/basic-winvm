// Graphics statement compilation.
use super::{Compiler, Op, Token};

impl Compiler {
    pub(super) fn screen_statement(&mut self) -> Result<(), String> {
        let mut mask = 1u32;

        // SCREEN mode
        self.expression(1)?;

        // color switch, active page, visible page
        for index in 1..4 {
            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();

            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }
        }

        self.emit_arg(Op::Screen, mask);

        Ok(())
    }

    pub(super) fn raw_xy(&mut self) -> Result<(), String> {
        self.expect(Token::LParen)?;
        self.expression(1)?;
        self.expect(Token::Comma)?;
        self.expression(1)?;
        self.expect(Token::RParen)?;

        Ok(())
    }

    pub(super) fn graphics_xy(&mut self) -> Result<(), String> {
        self.graphics_xy_from(false)
    }

    pub(super) fn graphics_xy_from(&mut self, previous: bool) -> Result<(), String> {
        let mut flags = 0u32;

        if self.peek() == &Token::Step {
            self.advance();

            flags |= 1;
        }

        if previous {
            flags |= 2;
        }

        self.raw_xy()?;
        self.emit_arg(Op::MapCoord, flags);

        Ok(())
    }

    pub(super) fn pixel_statement(&mut self, op: Op) -> Result<(), String> {
        self.graphics_xy()?;

        let mut has_color = 0;

        if self.peek() == &Token::Comma {
            self.advance();

            self.expression(1)?;

            has_color = 1;
        }

        self.emit_arg(op, has_color);

        Ok(())
    }

    pub(super) fn line_statement(&mut self) -> Result<(), String> {
        let mut flags = 0u32;

        // 시작점 생략 여부
        if self.peek() == &Token::Minus {
            flags |= 8;
        } else {
            self.graphics_xy()?;
        }

        self.expect(Token::Minus)?;
        self.graphics_xy_from((flags & 8) == 0)?;

        // 색상
        if self.peek() == &Token::Comma {
            self.advance();

            if !self.at_statement_end() && self.peek() != &Token::Comma {
                self.expression(1)?;

                flags |= 1;
            }

            // B 또는 BF
            if self.peek() == &Token::Comma {
                self.advance();

                if !self.at_statement_end() && self.peek() != &Token::Comma {
                    match self.advance() {
                        Token::Ident(name) if name == "B" => {
                            flags |= 2;
                        }

                        Token::Ident(name) if name == "BF" => {
                            flags |= 4;
                        }

                        other => {
                            return Err(format!("expected B or BF, got {other:?}"));
                        }
                    }
                }

                // 스타일 마스크
                if self.peek() == &Token::Comma {
                    self.advance();

                    if (flags & 4) != 0 {
                        return Err("BF cannot use line style".into());
                    }

                    self.expression(1)?;

                    flags |= 16;
                }
            }
        }

        self.emit_arg(Op::Line, flags);

        Ok(())
    }

    pub(super) fn circle_statement(&mut self) -> Result<(), String> {
        self.graphics_xy()?;
        self.expect(Token::Comma)?;
        self.expression(1)?;

        let mut mask = 0u32;

        // color, start, end, aspect
        for index in 0..4 {
            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();

            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }
        }

        self.emit_arg(Op::Circle, mask);

        Ok(())
    }

    pub(super) fn paint_statement(&mut self) -> Result<(), String> {
        self.graphics_xy()?;

        let mut mask = 0u32;

        for index in 0..2 {
            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();

            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }
        }

        self.emit_arg(Op::Paint, mask);

        Ok(())
    }

    pub(super) fn pcopy_statement(&mut self) -> Result<(), String> {
        // 원본 페이지
        self.expression(1)?;
        self.expect(Token::Comma)?;
        // 대상 페이지
        self.expression(1)?;
        self.emit(Op::Pcopy);

        Ok(())
    }

    pub(super) fn sprite_array(&mut self) -> Result<u32, String> {
        let name = match self.advance() {
            Token::Ident(name) => name,

            other => {
                return Err(format!("expected sprite array, got {other:?}"));
            }
        };

        let slot = self.array_slot(name)?;

        if slot > 0x0fff_ffff {
            return Err("too many arrays".into());
        }

        let indexed = if self.peek() == &Token::LParen {
            self.array_args()?;

            true
        } else {
            false
        };

        let operand = (slot << 4) | (if indexed { 8 } else { 0 });

        Ok(operand)
    }

    pub(super) fn get_sprite_statement(&mut self) -> Result<(), String> {
        self.graphics_xy()?;
        self.expect(Token::Minus)?;
        self.graphics_xy_from(true)?;
        self.expect(Token::Comma)?;

        let operand = self.sprite_array()?;

        self.emit_arg(Op::GetSprite, operand);

        Ok(())
    }

    pub(super) fn put_sprite_statement(&mut self) -> Result<(), String> {
        self.graphics_xy()?;

        self.expect(Token::Comma)?;

        let operand = self.sprite_array()?;

        // 기본값 XOR
        let mut mode = 4u32;

        if self.peek() == &Token::Comma {
            self.advance();

            mode = match self.advance() {
                Token::Pset => 0,
                Token::Preset => 1,
                Token::And => 2,
                Token::Or => 3,
                Token::Xor => 4,

                other => {
                    return Err(format!("invalid PUT mode: {other:?}"));
                }
            };
        }

        self.emit_arg(Op::PutSprite, operand | mode);

        Ok(())
    }

    pub(super) fn palette_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit_arg(Op::Palette, 0);

            return Ok(());
        }

        self.expression(1)?;
        self.expect(Token::Comma)?;
        self.expression(1)?;
        self.emit_arg(Op::Palette, 1);

        Ok(())
    }

    pub(super) fn view_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit_arg(Op::SetView, 0);

            return Ok(());
        }

        let mut flags = 1u32;

        if self.peek() == &Token::Screen {
            self.advance();

            flags |= 2;
        }

        self.raw_xy()?;
        self.expect(Token::Minus)?;
        self.raw_xy()?;

        for index in 0..2 {
            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();

            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                flags |= 1 << (index + 2);
            }
        }

        self.emit_arg(Op::SetView, flags);

        Ok(())
    }

    pub(super) fn window_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit_arg(Op::SetWindow, 0);

            return Ok(());
        }

        let mut flags = 1u32;

        if self.peek() == &Token::Screen {
            self.advance();

            flags |= 2;
        }

        self.raw_xy()?;
        self.expect(Token::Minus)?;
        self.raw_xy()?;
        self.emit_arg(Op::SetWindow, flags);

        Ok(())
    }
}
