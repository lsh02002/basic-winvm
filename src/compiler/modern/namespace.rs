use super::{qualified, Compiler, Token};

impl Compiler {
    pub(super) fn modern_symbol(&self, name: &str) -> String {
        qualified(
            self.modern.as_ref().unwrap().current_module.as_deref(),
            name,
        )
    }

    pub(in crate::compiler) fn modern_qualified_name(
        &mut self,
        name: String,
    ) -> Result<String, String> {
        let is_module = self
            .modern
            .as_ref()
            .is_some_and(|m| m.modules.contains(&name));

        if is_module && self.peek() == &Token::Dot {
            self.advance();

            let member = self.record_identifier()?;

            Ok(format!("{name}.{member}"))
        } else {
            Ok(name)
        }
    }

    pub(super) fn begin_module(&mut self) -> Result<(), String> {
        let Token::Ident(name) = self.advance() else {
            return Err("expected MODULE name".into());
        };

        self.expect(Token::Eof)?;

        let m = self.modern.as_mut().unwrap();

        if m.current_module.is_some() || m.active.is_some() || !m.blocks.is_empty() {
            return Err("MODULE must start outside procedures and blocks".into());
        }

        let main = std::mem::take(&mut m.scopes[0]);

        m.module_globals.insert(String::new(), main);
        m.current_module = Some(name);

        Ok(())
    }

    pub(super) fn end_module(&mut self) -> Result<(), String> {
        self.expect(Token::Eof)?;

        let m = self.modern.as_mut().unwrap();

        if m.active.is_some() || !m.blocks.is_empty() || m.record.is_some() {
            return Err("close procedures, blocks and records before END MODULE".into());
        }

        let name = m.current_module.take().ok_or("END MODULE without MODULE")?;
        let scope = std::mem::take(&mut m.scopes[0]);

        m.module_globals.insert(name, scope);
        m.scopes[0] = m.module_globals.remove("").unwrap_or_default();

        Ok(())
    }
}
