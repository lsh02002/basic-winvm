use super::{BasicType, Compiler, Op, Token};
use crate::compiler::modern::PendingClass;

impl Compiler {
    pub(in crate::compiler) fn modern_new_object(&mut self) -> Result<(), String> {
        let name = self.record_identifier()?;
        let name = self.modern_qualified_name(name)?;
        if matches!(name.as_str(), "LIST" | "DICTIONARY") {
            return self.modern_new_collection(&name);
        }
        let symbol = self.modern_symbol(&name);

        let id = self
            .chunk
            .records
            .iter()
            .position(|r| r.name == symbol)
            .ok_or_else(|| format!("Unknown class {symbol}"))?;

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

            Token::Event => {
                self.finish_class_layout()?;
                self.advance();
                self.modern_event_declaration()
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
        self.modern
            .as_mut()
            .unwrap()
            .class
            .as_mut()
            .unwrap()
            .type_id = Some(id);

        Ok(())
    }

    pub(super) fn modern_method_call(&mut self, name: &str, statement: bool) -> Result<(), String> {
        let binding = self.checked_binding(name)?;

        if binding.kind.is_collection() {
            return self.modern_collection_call(name, binding.kind, statement);
        }

        let BasicType::Object(id) = binding.kind else {
            return Err("Method call requires an object".into());
        };

        if binding.array {
            return Err("Object arrays are not supported".into());
        }

        self.expect(Token::Dot)?;

        let method = self.record_identifier()?;
        let class = self.chunk.records.get(id as usize).ok_or("Invalid class")?;
        let symbol = format!("{}.{}", class.name, method);
        let signature = self
            .modern
            .as_ref()
            .unwrap()
            .procedures
            .get(&symbol)
            .ok_or_else(|| format!("Unknown method {symbol}"))?;

        if !self.chunk.method_slots.contains(&signature.slot) {
            return Err(format!("{symbol} is not an instance method"));
        }

        let slot = self.modern_scalar_slot(name)?;

        // 객체 참조를 첫 번째 매개변수(Me)로 전달
        self.emit_arg(Op::GetGlobal, slot);

        self.modern_call_symbol(&symbol, statement, 1)
    }
}
