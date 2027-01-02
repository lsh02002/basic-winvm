use super::{check_name, BasicType, Compiler, Op, Signature, Token};
use std::collections::HashSet;

const GET_PREFIX: &str = "@PROPERTY_GET_";
const SET_PREFIX: &str = "@PROPERTY_SET_";

fn accessor_name(name: &str, getter: bool) -> String {
    format!("{}{name}", if getter { GET_PREFIX } else { SET_PREFIX })
}

pub(super) fn accessor_symbol(class: &str, name: &str, getter: bool) -> String {
    format!("{class}.{}", accessor_name(name, getter))
}

fn member_name(t: &Token) -> Option<&str> {
    match t {
        Token::Ident(name) => Some(name.as_str()),
        Token::Name => Some("NAME"),
        Token::Width => Some("WIDTH"),
        Token::Color => Some("COLOR"),
        Token::Point => Some("POINT"),
        Token::Key => Some("KEY"),
        Token::Line => Some("LINE"),
        Token::Screen => Some("SCREEN"),
        Token::Window => Some("WINDOW"),
        Token::View => Some("VIEW"),
        _ => None,
    }
}

pub(super) fn lower_property_line(
    tokens: Vec<Token>,
    active: &mut Option<bool>,
    in_class: bool,
) -> Result<Vec<Token>, String> {
    use Token::*;

    if matches!(tokens.first(), Some(Property)) {
        if !in_class {
            return Err("PROPERTY must be declared inside CLASS".into());
        }

        if active.is_some() {
            return Err("Nested PROPERTY is not supported".into());
        }

        let getter = match tokens.as_slice() {
            [Property, Get, _, LParen, RParen, As, ty @ .., Eof] if !ty.is_empty() => true,

            [Property, Set, _, LParen, Ident(_), As, ty @ .., RParen, Eof]
                if !ty.is_empty() && !ty.contains(&Comma) =>
            {
                false
            }

            _ => {
                return Err("Use PROPERTY GET name() AS type or \
                     PROPERTY SET name(value AS type)"
                    .into());
            }
        };

        let name = member_name(&tokens[2]).ok_or("Expected property name")?;

        check_name(name)?;

        if BasicType::from_name(name).is_some() {
            return Err("Use AS for property types".into());
        }

        let mut lowered = vec![
            if getter { Function } else { Sub },
            Ident(accessor_name(name, getter)),
        ];

        lowered.extend_from_slice(&tokens[3..]);

        *active = Some(getter);

        return Ok(lowered);
    }

    if matches!(tokens.as_slice(), [End, Property, Eof]) {
        let getter = active.take().ok_or("END PROPERTY without PROPERTY")?;

        return Ok(vec![End, if getter { Function } else { Sub }, Eof]);
    }

    if active.is_some()
        && matches!(
            tokens.as_slice(),
            [End, Property | Sub | Function | Class | Module, ..]
                | [Sub | Function | Class | Type | Struct | Module, ..]
        )
    {
        return Err("Close the accessor with END PROPERTY".into());
    }

    Ok(tokens)
}

impl Compiler {
    pub(super) fn modern_try_property_get(&mut self, name: &str) -> Result<bool, String> {
        let Some((getter, _)) = self.property_signatures(name)? else {
            return Ok(false);
        };

        let getter = getter.ok_or("Write-only property")?;

        self.expect(Token::Dot)?;
        self.record_identifier()?;

        if matches!(self.peek(), Token::Dot | Token::LParen) {
            return Err("Chained or indexed properties are not supported".into());
        }

        let slot = self.modern_scalar_slot(name)?;

        self.emit_arg(Op::GetGlobal, slot);
        self.emit_accessor_call(getter, 1);

        Ok(true)
    }

    pub(super) fn modern_try_property_set(&mut self, name: &str) -> Result<bool, String> {
        let Some((_, setter)) = self.property_signatures(name)? else {
            return Ok(false);
        };

        let setter = setter.ok_or("Read-only property")?;

        self.expect(Token::Dot)?;
        self.record_identifier()?;
        self.expect(Token::Eq)?;

        let slot = self.modern_scalar_slot(name)?;

        self.emit_arg(Op::GetGlobal, slot);
        self.expression(1)?;

        self.emit_accessor_call(setter, 2);

        Ok(true)
    }

    fn property_signatures(
        &self,
        name: &str,
    ) -> Result<Option<(Option<Signature>, Option<Signature>)>, String> {
        let binding = self.checked_binding(name)?;

        let BasicType::Object(id) = binding.kind else {
            return Ok(None);
        };

        if binding.array {
            return Err("Object arrays are not supported".into());
        }

        let Some(name_token) = self.tokens.get(self.pos + 1) else {
            return Ok(None);
        };

        let Some(member) = member_name(name_token) else {
            return Ok(None);
        };

        let class = self.chunk.records.get(id as usize).ok_or("Invalid class")?;

        let m = self.modern.as_ref().unwrap();

        let getter = m
            .procedures
            .get(&accessor_symbol(&class.name, member, true))
            .copied();

        let setter = m
            .procedures
            .get(&accessor_symbol(&class.name, member, false))
            .copied();

        if getter.is_none() && setter.is_none() {
            Ok(None)
        } else {
            Ok(Some((getter, setter)))
        }
    }

    fn emit_accessor_call(&mut self, signature: Signature, argc: u32) {
        self.modern
            .as_mut()
            .unwrap()
            .calls
            .push((signature.slot, argc, self.line));

        self.emit_arg(Op::CallUser, ((signature.slot as u32) << 8) | argc);
    }

    pub(super) fn validate_class_properties(&self) -> Result<(), String> {
        let m = self.modern.as_ref().unwrap();

        for &id in &self.chunk.class_ids {
            let class = self.chunk.records.get(id as usize).ok_or("Invalid class")?;

            let prefix = format!("{}.", class.name);

            let names: HashSet<&str> = m
                .procedures
                .keys()
                .filter_map(|symbol| symbol.strip_prefix(prefix.as_str()))
                .filter_map(|name| {
                    name.strip_prefix(GET_PREFIX)
                        .or_else(|| name.strip_prefix(SET_PREFIX))
                })
                .collect();

            for name in names {
                if class.fields.iter().any(|field| field.name == name)
                    || m.procedures.contains_key(&format!("{}.{name}", class.name))
                {
                    return Err(format!("Duplicate class member {}.{name}", class.name));
                }

                let getter = m
                    .procedures
                    .get(&accessor_symbol(&class.name, name, true))
                    .map(|sig| {
                        self.chunk
                            .functions
                            .iter()
                            .find(|f| f.slot == sig.slot)
                            .ok_or("Missing property getter")
                    })
                    .transpose()?;

                let setter = m
                    .procedures
                    .get(&accessor_symbol(&class.name, name, false))
                    .map(|sig| {
                        self.chunk
                            .functions
                            .iter()
                            .find(|f| f.slot == sig.slot)
                            .ok_or("Missing property setter")
                    })
                    .transpose()?;

                let receiver = BasicType::Object(id);

                if let Some(get) = getter {
                    if !get.returns_value || get.params.len() != 1 || get.params[0] != receiver {
                        return Err(format!(
                            "Invalid getter signature for {}.{name}",
                            class.name
                        ));
                    }
                }

                if let Some(set) = setter {
                    if set.returns_value || set.params.len() != 2 || set.params[0] != receiver {
                        return Err(format!(
                            "Invalid setter signature for {}.{name}",
                            class.name
                        ));
                    }
                }

                if let (Some(get), Some(set)) = (getter, setter) {
                    if get.result_type != set.params[1] {
                        return Err(format!(
                            "PROPERTY GET/SET type mismatch for {}.{name}",
                            class.name
                        ));
                    }
                }
            }
        }

        Ok(())
    }
}
