use super::{check_name, key, BasicType, Compiler, HashSet, Op, Token};

use super::property::accessor_symbol;
use crate::chunk::{EventBinding, EventDefinition};

impl Compiler {
    pub(in crate::compiler) fn modern_raise_event(&mut self) -> Result<(), String> {
        let m = self.modern.as_ref().unwrap();

        if m.active.is_none() {
            return Err("RAISEEVENT requires a class method".into());
        }

        let class_id = m
            .class
            .as_ref()
            .and_then(|class| class.type_id)
            .ok_or("RAISEEVENT requires a class method")?;

        let name = self.record_identifier()?;
        let event_id = self.event_id(class_id, &name)?;
        let expected = self.chunk.events[event_id as usize].params.len();
        let slot = self.modern_scalar_slot("ME")?;

        self.emit_arg(Op::GetGlobal, slot);
        self.expect(Token::LParen)?;

        let mut argc = 0usize;

        if self.peek() != &Token::RParen {
            loop {
                self.expression(1)?;
                argc += 1;

                if self.peek() != &Token::Comma {
                    break;
                }

                self.advance();
            }
        }

        self.expect(Token::RParen)?;

        if argc != expected {
            return Err(format!(
                "Event {name} expects {expected} arguments, got {argc}"
            ));
        }

        self.emit_arg(Op::RaiseEvent, event_id);

        Ok(())
    }

    pub(super) fn modern_event_declaration(&mut self) -> Result<(), String> {
        let class_id = self
            .modern
            .as_ref()
            .unwrap()
            .class
            .as_ref()
            .and_then(|c| c.type_id)
            .ok_or("EVENT must be declared inside CLASS")?;

        let name = self.record_identifier()?;

        check_name(&name)?;

        if BasicType::from_name(&name).is_some() {
            return Err("Event names cannot have type suffixes".into());
        }

        let class = self
            .chunk
            .records
            .get(class_id as usize)
            .ok_or("Invalid class")?;

        let m = self.modern.as_ref().unwrap();

        if self
            .chunk
            .events
            .iter()
            .any(|event| event.class_id == class_id && event.name == name)
            || class.fields.iter().any(|field| field.name == name)
            || m.procedures.contains_key(&format!("{}.{name}", class.name))
            || m.procedures
                .contains_key(&accessor_symbol(&class.name, &name, true))
            || m.procedures
                .contains_key(&accessor_symbol(&class.name, &name, false))
        {
            return Err(format!("Duplicate class member {}.{name}", class.name));
        }

        self.expect(Token::LParen)?;

        let mut params = Vec::new();
        let mut names = HashSet::new();

        if self.peek() != &Token::RParen {
            loop {
                let Token::Ident(param) = self.advance() else {
                    return Err("Expected event parameter name".into());
                };

                check_name(&param)?;

                if !names.insert(key(&param)) {
                    return Err(format!("Duplicate event parameter {param}"));
                }

                if params.len() >= 255 {
                    return Err("Too many event parameters".into());
                }

                if self.peek() != &Token::As {
                    return Err("Event parameters require AS type".into());
                }

                params.push(self.parse_type(&param)?);

                if self.peek() != &Token::Comma {
                    break;
                }

                self.advance();
            }
        }

        self.expect(Token::RParen)?;
        self.expect(Token::Eof)?;

        self.chunk.events.push(EventDefinition {
            class_id,
            name,
            params,
        });

        Ok(())
    }

    fn event_id(&self, class_id: u32, name: &str) -> Result<u32, String> {
        let id = self
            .chunk
            .events
            .iter()
            .position(|event| event.class_id == class_id && event.name == name)
            .ok_or_else(|| format!("Unknown event {name}; declare EVENT first"))?;

        u32::try_from(id).map_err(|_| "Too many events".into())
    }

    pub(in crate::compiler) fn modern_event_handler(&mut self, add: bool) -> Result<(), String> {
        let Token::Ident(receiver) = self.advance() else {
            return Err("Expected event source object".into());
        };

        let receiver = self.modern_qualified_name(receiver)?;

        let binding = self.checked_binding(&receiver)?;

        let BasicType::Object(class_id) = binding.kind else {
            return Err("Event source must be an object".into());
        };

        if binding.array {
            return Err("Object arrays are not supported".into());
        }

        self.expect(Token::Dot)?;

        let name = self.record_identifier()?;

        let event_id = self.event_id(class_id, &name)?;

        self.expect(Token::Comma)?;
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
            .ok_or_else(|| format!("Unknown event handler {symbol}"))?;

        if signature.returns_value || self.chunk.method_slots.contains(&signature.slot) {
            return Err("Event handler must be a module-level SUB".into());
        }

        let binding_id = u32::try_from(self.chunk.event_bindings.len())
            .map_err(|_| "Too many event bindings")?;

        self.chunk.event_bindings.push(EventBinding {
            event_id,
            handler_slot: signature.slot,
            line: self.line,
        });

        let slot = self.modern_scalar_slot(&receiver)?;

        self.emit_arg(Op::GetGlobal, slot);

        self.emit_arg(
            if add {
                Op::AddHandler
            } else {
                Op::RemoveHandler
            },
            binding_id,
        );

        Ok(())
    }

    pub(super) fn validate_event_bindings(&self) -> Result<(), String> {
        for binding in &self.chunk.event_bindings {
            let event = self
                .chunk
                .events
                .get(binding.event_id as usize)
                .ok_or("Invalid event binding")?;

            let handler = self
                .chunk
                .functions
                .iter()
                .find(|function| function.slot == binding.handler_slot)
                .ok_or("Missing event handler")?;

            if handler.returns_value
                || !handler.modern
                || self.chunk.method_slots.contains(&binding.handler_slot)
                || handler.params != event.params
            {
                return Err(format!(
                    "line {}: Event handler signature mismatch for {}",
                    binding.line, event.name
                ));
            }
        }

        Ok(())
    }
}
