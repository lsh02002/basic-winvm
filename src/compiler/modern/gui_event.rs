use super::{Compiler, Op, Token};

impl Compiler {
    pub(in crate::compiler) fn modern_gui_handler(&mut self, add: bool) -> Result<(), String> {
        self.expect(Token::LParen)?;

        // Control ID
        self.expression(1)?;

        self.expect(Token::Comma)?;

        // Event Name
        self.expression(1)?;

        self.expect(Token::Comma)?;

        // AddressOf
        self.expect(Token::AddressOf)?;

        let Token::Ident(handler) = self.advance() else {
            return Err("Expected SUB name after ADDRESSOF".into());
        };

        let handler = self.modern_qualified_name(handler)?;

        let symbol = self.modern_symbol(&handler);

        let signature = *self
            .modern
            .as_ref()
            .unwrap()
            .procedures
            .get(&symbol)
            .ok_or_else(|| format!("Unknown GUI event handler {symbol}"))?;

        if signature.returns_value
            || self.chunk.method_slots.contains(&signature.slot)
            || self.chunk.async_slots.contains(&signature.slot)
        {
            return Err("GUI event handler must be a module-level SUB".into());
        }

        self.expect(Token::RParen)?;

        // 기존 함수 인자 개수 검증 시스템 활용
        self.modern
            .as_mut()
            .unwrap()
            .calls
            .push((signature.slot, 0, self.line));

        let opcode = if add {
            Op::GuiAddHandler
        } else {
            Op::GuiRemoveHandler
        };

        let slot = u32::try_from(signature.slot).map_err(|_| "Invalid handler slot")?;

        self.emit_arg(opcode, slot);

        Ok(())
    }
}
