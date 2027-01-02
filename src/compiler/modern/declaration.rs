use super::{key, BasicType, Binding, Compiler, Op, Token};

impl Compiler {
    pub(super) fn parse_type(&mut self, name: &str) -> Result<BasicType, String> {
        let suffix = BasicType::from_name(name);

        if self.peek() != &Token::As {
            return Ok(suffix.unwrap_or(BasicType::Single));
        }

        self.advance();

        let t = self.record_identifier()?;
        let t = self.modern_qualified_name(t)?;

        let kind = match t.as_str() {
            "INTEGER" => BasicType::Integer,
            "SINGLE" => BasicType::Single,
            "DOUBLE" => BasicType::Double,
            "STRING" => BasicType::Text,
            "BOOLEAN" => BasicType::Boolean,
            "LIST" => BasicType::List,
            "DICTIONARY" => BasicType::Dictionary,
            "CLOSURE" => BasicType::Closure,
            "TASK" => BasicType::Task,
            // 사용자 정의 자료형 검색
            _ => {
                let t = self.modern_symbol(&t);

                let id = self
                    .chunk
                    .records
                    .iter()
                    .position(|record| record.name == t)
                    .ok_or_else(|| format!("Unknown type {t}; declare TYPE first"))?;

                let id = u32::try_from(id).map_err(|_| "Too many types")?;

                if self.chunk.class_ids.contains(&id) {
                    BasicType::Object(id)
                } else {
                    BasicType::Record(id)
                }
            }
        };

        if suffix.is_some_and(|t| t != kind) {
            return Err("Type suffix and AS type disagree".into());
        }

        Ok(kind)
    }

    pub(super) fn emit_default(&mut self, kind: BasicType) -> Result<(), String> {
        if kind == BasicType::Task {
            self.emit(Op::NullTask);
        } else if kind == BasicType::Closure {
            self.emit(Op::NullClosure);
        } else if kind.is_collection() {
            self.emit_arg(Op::NullCollection, u32::from(kind == BasicType::Dictionary));
        } else if let BasicType::Object(type_id) = kind {
            self.emit_arg(Op::NullObject, type_id);
        } else if let BasicType::Record(type_id) = kind {
            self.emit_arg(Op::NewRecord, type_id);
        } else if kind == BasicType::Boolean {
            self.emit_arg(Op::BoolConstant, 0);
        } else if kind == BasicType::Text {
            let index = self.chunk.string_constant(String::new())?;

            self.emit_arg(Op::StringConstant, index);
        } else {
            let index = self.chunk.constant(0.0)?;

            self.emit_arg(Op::Constant, index);
        }

        Ok(())
    }

    pub(in crate::compiler) fn modern_dim(&mut self) -> Result<(), String> {
        self.modern_declaration(false)
    }

    pub(in crate::compiler) fn modern_const(&mut self) -> Result<(), String> {
        self.modern_declaration(true)
    }

    fn modern_declaration(&mut self, read_only: bool) -> Result<(), String> {
        loop {
            let Token::Ident(name) = self.advance() else {
                return Err("Expected name after DIM or CONST".into());
            };

            self.check_declaration(&name)?;

            // 배열 선언
            if self.peek() == &Token::LParen {
                if read_only {
                    return Err("CONST arrays are not supported".into());
                }

                if self.modern.as_ref().unwrap().scopes.len() != 1 {
                    return Err("Only module-level arrays are supported".into());
                }

                self.array_args()?;

                let kind = self.parse_type(&name)?;

                if matches!(
                    kind,
                    BasicType::Record(_)
                        | BasicType::Object(_)
                        | BasicType::Closure
                        | BasicType::Task
                ) || kind.is_collection()
                {
                    return Err(
                        "Arrays of reference types and records are not supported yet".into(),
                    );
                }

                let slot = u32::try_from(self.chunk.arrays.len()).map_err(|_| "Too many arrays")?;

                self.chunk
                    .arrays
                    .push(format!("{}{}", key(&name), kind.suffix()));

                self.insert_binding(
                    &name,
                    Binding {
                        slot,
                        kind,
                        array: true,
                        read_only: false,
                    },
                );

                self.emit_arg(Op::DimArray, slot);
            } else {
                // 일반 변수 또는 상수 선언
                let kind = self.parse_type(&name)?;

                if self.peek() == &Token::Eq {
                    self.advance();
                    self.expression(1)?;
                } else if read_only {
                    return Err("CONST requires an initializer".into());
                } else {
                    self.emit_default(kind)?;
                }

                let slot = self.allocate_scalar(&name, kind)?;

                self.insert_binding(
                    &name,
                    Binding {
                        slot,
                        kind,
                        array: false,
                        read_only,
                    },
                );

                // 선언 시 최초 값 저장
                self.emit_arg(Op::SetGlobal, slot);
            }

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }
}
