// Precedence-climbing expression compiler.
use super::{Compiler, Op, Token};

impl Compiler {
    // Pratt / precedence climbing: prefix first, then infix while binding
    // power permits. Every expression leaves exactly one value on the stack.
    pub(super) fn expression(&mut self, min_prec: u8) -> Result<(), String> {
        use Token::*;
        match self.advance() {
            Number(n) => {
                let index = self.chunk.constant(n)?;
                self.emit_arg(Op::Constant, index);
            }
            Ident(name) if self.modern.is_some() && name == "AWAIT" => {
                self.expression(12)?;
                self.emit(Op::AwaitTask);
            }
            Ident(name) if self.modern.is_some() && name == "DELAY" => {
                self.expect(LParen)?;
                self.expression(1)?;
                self.expect(RParen)?;

                self.emit(Op::DelayTask);
            }
            Ident(name) if self.modern.is_some() && name == "LAMBDA" => {
                self.modern_lambda()?;
            }
            Ident(name) if self.modern.is_some() && name == "GUIISOPEN" => {
                self.expect(LParen)?;
                self.expect(RParen)?;

                self.emit(Op::GuiIsOpen);
            }
            Ident(name)
                if self.modern.is_some()
                    && matches!(
                        name.as_str(),
                        "GUIGETTEXT" | "GUIISCHECKED" | "GUISELECTEDINDEX"
                    ) =>
            {
                let opcode = match name.as_str() {
                    "GUIGETTEXT" => Op::GuiGetText,
                    "GUIISCHECKED" => Op::GuiIsChecked,
                    "GUISELECTEDINDEX" => Op::GuiSelectedIndex,
                    _ => unreachable!(),
                };
                self.expect(LParen)?;
                self.expression(1)?;
                self.expect(RParen)?;
                self.emit(opcode);
            }
            Ident(name)
                if self.modern.is_some()
                    && matches!(name.as_str(), "GUIGETPROGRESS" | "GUIMESSAGEBOX") =>
            {
                let (opcode, argc) = match name.as_str() {
                    "GUIGETPROGRESS" => (Op::GuiGetProgress, 1),
                    "GUIMESSAGEBOX" => (Op::GuiMessageBox, 3),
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
                        "GUIOPENFILEDIALOG"
                            | "GUISAVEFILEDIALOG"
                            | "GUIGRIDGETCELL"
                            | "GUIGRIDSELECTEDROW"
                            | "GUIGRIDROWCOUNT"
                            | "GUITREESELECTEDNODE"
                            | "GUITABSELECTEDINDEX"
                    ) =>
            {
                let (opcode, argc) = match name.as_str() {
                    "GUIOPENFILEDIALOG" => (Op::GuiOpenFileDialog, 2),
                    "GUISAVEFILEDIALOG" => (Op::GuiSaveFileDialog, 2),
                    "GUIGRIDGETCELL" => (Op::GuiGridGetCell, 3),
                    "GUIGRIDSELECTEDROW" => (Op::GuiGridSelectedRow, 1),
                    "GUIGRIDROWCOUNT" => (Op::GuiGridRowCount, 1),
                    "GUITREESELECTEDNODE" => (Op::GuiTreeSelectedNode, 1),
                    "GUITABSELECTEDINDEX" => (Op::GuiTabSelectedIndex, 1),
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
                if self.modern.is_some() && super::database::expression_spec(&name).is_some() =>
            {
                let call = super::database::expression_spec(&name).unwrap();
                self.compile_db_call(call)?;
            }
            Ident(name)
                if self.modern.is_some()
                    && super::multi_window::expression_spec(&name).is_some() =>
            {
                let spec = super::multi_window::expression_spec(&name).unwrap();
                self.compile_window_call(spec)?;
            }
            Ident(name) => {
                let name = self.modern_qualified_name(name)?;
                if self.modern.is_some() && self.peek() == &Token::Dot {
                    self.modern_read_member(&name)?;
                } else if self.modern.is_some()
                    && self.peek() == &Token::LParen
                    && self
                        .modern_binding(&name)
                        .is_some_and(|b| b.kind == crate::value::BasicType::Closure)
                {
                    // ★ Closure 호출 처리 추가
                    self.modern_call_closure(&name)?;
                } else if self.modern.is_some() && self.modern_has_procedure(&name) {
                    self.modern_call(&name, false)?;
                } else if name.starts_with("FN") && self.modern.is_none() {
                    self.user_function_call(&name)?;
                } else if name.starts_with("FN") {
                    self.user_function_call(&name)?;
                } else if let Some(slot) = self.local_slot(&name) {
                    if self.peek() == &Token::LParen {
                        return Err("function parameter cannot be indexed".into());
                    }

                    self.emit_arg(Op::GetLocal, slot);
                } else if let Some(id) = crate::string_functions::lookup(&name) {
                    self.string_function(id)?;
                } else if let Some(id) = crate::builtins::lookup(&name) {
                    self.builtin_function(id)?;
                } else if self.peek() == &Token::LParen {
                    let slot = self.array_slot(name)?;

                    self.array_args()?;

                    self.emit_arg(Op::GetArray, slot);
                } else {
                    let slot = self.global(name)?;

                    self.emit_arg(Op::GetGlobal, slot);
                }
            }
            StringLit(value) => {
                let index = self.chunk.string_constant(value)?;
                self.emit_arg(Op::StringConstant, index);
            }
            InkeyString => {
                self.emit(Op::InkeyString);
            }
            InputDollar => {
                self.expect(LParen)?;
                self.expression(1)?;
                self.expect(RParen)?;
                self.emit(Op::InputDollar);
            }
            Minus => {
                self.expression(12)?;
                self.emit(Op::Neg);
            }
            Plus => {
                self.expression(12)?;
            }
            Not => {
                self.expression(6)?;
                self.emit(Op::Not);
            }
            LParen => {
                self.expression(1)?;
                self.expect(RParen)?;
            }
            Point => {
                self.expect(Token::LParen)?;
                self.expression(1)?;

                if self.peek() == &Token::Comma {
                    self.advance();
                    self.expression(1)?;
                    self.expect(Token::RParen)?;
                    self.emit_arg(Op::MapCoord, 0);
                    self.emit(Op::Point);
                } else {
                    self.expect(Token::RParen)?;
                    self.emit(Op::PointCoord);
                }
            }
            Screen => {
                self.raw_xy()?;
                self.emit(Op::ScreenChar);
            }
            True => {
                self.emit_arg(Op::BoolConstant, 1);
            }
            False => {
                self.emit_arg(Op::BoolConstant, 0);
            }
            New if self.modern.is_some() => {
                self.modern_new_object()?;
            }
            other => {
                return Err(format!("expected expression, got {other:?}"));
            }
        }
        while let Some((prec, op)) = infix(self.peek()) {
            if prec < min_prec {
                break;
            }
            self.advance();
            // +1 makes operators at the same precedence left-associative.
            self.expression(prec + 1)?;
            self.emit(op);
        }
        Ok(())
    }
}

fn infix(token: &Token) -> Option<(u8, Op)> {
    use Token::*;

    Some(match token {
        // 논리 연산
        Imp => (1, Op::Imp),
        Eqv => (2, Op::Eqv),
        Xor => (3, Op::Xor),
        Or => (4, Op::Or),
        And => (5, Op::And),

        // 비교 연산
        Eq => (7, Op::Eq),
        Ne => (7, Op::Ne),
        Lt => (7, Op::Lt),
        Le => (7, Op::Le),
        Gt => (7, Op::Gt),
        Ge => (7, Op::Ge),

        // 산술 연산
        Plus => (8, Op::Add),
        Minus => (8, Op::Sub),

        Mod => (9, Op::Mod),

        Backslash => (10, Op::IntDiv),

        Star => (11, Op::Mul),
        Slash => (11, Op::Div),

        Caret => (13, Op::Pow),

        _ => {
            return None;
        }
    })
}
