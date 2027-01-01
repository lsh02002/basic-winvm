use super::{ Compiler, Token, Op };
use crate::compiler::modern::PendingClass;

impl Compiler {
    pub(in crate::compiler) fn modern_new_object(&mut self) -> Result<(), String> {
        let name = self.record_identifier()?;
        let name = self.modern_qualified_name(name)?;
        let symbol = self.modern_symbol(&name);

        let id = self.chunk.records
            .iter()
            .position(|r| r.name == symbol)
            .ok_or_else(|| { format!("Unknown class {symbol}") })?;

        let id = u32::try_from(id).map_err(|_| "Too many classes")?;

        if !self.chunk.class_ids.contains(&id) {
            return Err(format!("{symbol} is not a CLASS"));
        }

        if self.peek() == &Token::LParen {
            self.advance();
            self.expect(Token::RParen)?;
        }

        self.emit_arg(Op::NewObject, id);

        Ok(())
    }

    pub(super) fn begin_class(&mut self) -> Result<(), String> {
        if self.modern.as_ref().unwrap().class.is_some() {
            return Err("Nested CLASS is not supported".into());
        }

        self.begin_record(false)?;

        let m = self.modern.as_mut().unwrap();
        let name = m.record.as_ref().unwrap().name.clone();

        m.class = Some(PendingClass {
            name,
            type_id: None,
        });

        Ok(())
    }

    pub(super) fn modern_class_line(&mut self) -> Result<(), String> {
        match self.peek().clone() {
            Token::Eof => Ok(()),

            Token::End => {
                self.advance();
                self.expect(Token::Class)?;
                self.expect(Token::Eof)?;

                self.finish_class_layout()?;

                self.modern.as_mut().unwrap().class = None;

                Ok(())
            }

            Token::Sub | Token::Function => {
                self.finish_class_layout()?;

                let returns_value = self.advance() == Token::Function;

                self.begin_procedure(returns_value)?;

                Ok(())
            }

            _ => {
                if self.modern.as_ref().unwrap().record.is_none() {
                    return Err("CLASS fields must be declared before methods".into());
                }

                self.modern_record_line()
            }
        }
    }

    fn finish_class_layout(&mut self) -> Result<(), String> {
        let m = self.modern.as_mut().unwrap();

        if m.class.as_ref().unwrap().type_id.is_some() {
            return Ok(());
        }

        let record = m.record.take().ok_or("Missing class layout")?;
        let id = self.finish_record(record, true)?;

        self.chunk.class_ids.push(id);
        self.modern.as_mut().unwrap().class.as_mut().unwrap().type_id = Some(id);

        Ok(())
    }
}
