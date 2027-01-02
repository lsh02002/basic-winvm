use super::{
    BasicType, Binding, Compiler, HashMap, Op, Procedure, ScopeBlock, Token, TryPhase,
    UserFunction, LOCAL_SLOT,
};

impl Compiler {
    pub(super) fn begin_procedure(&mut self, returns_value: bool) -> Result<(), String> {
        let m = self.modern.as_ref().unwrap();

        if m.active.is_some() || !m.blocks.is_empty() {
            return Err("Procedures must be declared at module level".into());
        }

        let Token::Ident(name) = self.advance() else {
            return Err("Expected procedure name".into());
        };

        if self.modern.as_ref().unwrap().modules.contains(&name) {
            return Err("procedure name is already a module".into());
        }

        let (symbol, receiver) = match self.modern.as_ref().unwrap().class.as_ref() {
            Some(class) => (format!("{}.{}", class.name, name), class.type_id),

            None => (self.modern_symbol(&name), None),
        };

        let signature = *self
            .modern
            .as_ref()
            .unwrap()
            .procedures
            .get(&symbol)
            .ok_or_else(|| format!("Missing procedure declaration: {symbol}"))?;

        // 프로시저용 스코프 생성
        self.modern.as_mut().unwrap().scopes.push(HashMap::new());

        let mut params = Vec::new();
        let mut debug_names = Vec::new();

        if let Some(id) = receiver {
            let kind = BasicType::Object(id);

            params.push(kind);
            debug_names.push("ME".to_owned());

            self.insert_binding(
                "ME",
                Binding {
                    slot: LOCAL_SLOT,
                    kind,
                    array: false,
                    read_only: true,
                },
            );
        }

        self.expect(Token::LParen)?;

        if self.peek() != &Token::RParen {
            loop {
                let Token::Ident(param) = self.advance() else {
                    return Err("Expected parameter name".into());
                };

                self.check_declaration(&param)?;

                if params.len() >= 255 {
                    return Err("Too many parameters".into());
                }

                let kind = self.parse_type(&param)?;

                let slot = LOCAL_SLOT | (params.len() as u32);

                params.push(kind);
                debug_names.push(param.clone());

                self.insert_binding(
                    &param,
                    Binding {
                        slot,
                        kind,
                        array: false,
                        read_only: false,
                    },
                );

                if self.peek() != &Token::Comma {
                    break;
                }

                self.advance();
            }
        }

        self.expect(Token::RParen)?;

        let result_type = if returns_value {
            self.parse_type(&name)?
        } else {
            BasicType::Single
        };

        self.expect(Token::Eof)?;

        // 일반 실행 흐름에서 함수 본문 건너뛰기
        let skip = self.emit_arg(Op::Jump, 0);

        let definition = self.chunk.functions.len();

        let entry = self.address()? as usize;

        self.chunk
            .debug_local_names
            .insert(signature.slot, debug_names);
        self.chunk.functions.push(UserFunction {
            slot: signature.slot,
            entry,

            local_types: params.clone(),
            params,

            result_type,
            modern: true,
            returns_value,
        });

        self.modern.as_mut().unwrap().active = Some(Procedure {
            definition,
            skip,
            returns_value,
            result_type,
        });

        Ok(())
    }

    pub(super) fn end_procedure(&mut self, returns_value: bool) -> Result<(), String> {
        self.expect(Token::Eof)?;

        let m = self.modern.as_mut().unwrap();

        if !m.blocks.is_empty() {
            return Err("Close all blocks before ending procedure".into());
        }

        let active = m.active.take().ok_or("END without procedure")?;

        if active.returns_value != returns_value {
            return Err("Procedure terminator mismatch".into());
        }

        m.scopes.pop();

        // 명시적 RETURN 없이 FUNCTION이 종료되면
        // 기본값을 반환
        if returns_value {
            self.emit_default(active.result_type)?;
        }

        self.emit(Op::ReturnFn);

        let end = self.address()?;

        self.chunk.patch(active.skip, end);

        Ok(())
    }

    pub(in crate::compiler) fn modern_has_procedure(&self, name: &str) -> bool {
        self.modern
            .as_ref()
            .unwrap()
            .procedures
            .contains_key(&self.modern_symbol(name))
    }

    pub(in crate::compiler) fn modern_call(
        &mut self,
        name: &str,
        statement: bool,
    ) -> Result<(), String> {
        let symbol = self.modern_symbol(name);

        self.modern_call_symbol(&symbol, statement, 0)
    }

    pub(in crate::compiler) fn modern_call_statement(&mut self) -> Result<(), String> {
        let Token::Ident(name) = self.advance() else {
            return Err("expected SUB name after CALL".into());
        };

        let name = self.modern_qualified_name(name)?;

        if self.peek() == &Token::Dot {
            self.modern_method_call(&name, true)
        } else {
            self.modern_call(&name, true)
        }
    }

    pub(in crate::compiler) fn modern_return(&mut self) -> Result<(), String> {
        // Finally 내부에서 Return 금지
        if self.modern.as_ref().unwrap().blocks.iter().any(|block| {
            matches!(
                block,
                ScopeBlock::Try {
                    phase: TryPhase::Finally,
                    ..
                }
            )
        }) {
            return Err("RETURN is not allowed inside FINALLY".into());
        }

        let returns_value = self
            .modern
            .as_ref()
            .unwrap()
            .active
            .as_ref()
            .ok_or("RETURN outside procedure")?
            .returns_value;

        if returns_value {
            self.expression(1)?;
        } else if !self.at_statement_end() {
            return Err("SUB cannot return a value".into());
        }

        self.emit(Op::ReturnFn);

        Ok(())
    }

    pub(super) fn modern_call_symbol(
        &mut self,
        symbol: &str,
        statement: bool,
        mut argc: u32,
    ) -> Result<(), String> {
        let signature = *self
            .modern
            .as_ref()
            .unwrap()
            .procedures
            .get(symbol)
            .ok_or_else(|| format!("undefined procedure {symbol}"))?;

        if signature.returns_value == statement {
            return Err((if statement {
                "FUNCTION must be used in an expression"
            } else {
                "SUB must be invoked with CALL"
            })
            .into());
        }

        self.expect(Token::LParen)?;

        if self.peek() != &Token::RParen {
            loop {
                if argc >= 255 {
                    return Err("Too many arguments".into());
                }

                self.expression(1)?;

                argc += 1;

                if self.peek() != &Token::Comma {
                    break;
                }

                self.advance();
            }
        }

        self.expect(Token::RParen)?;
        self.modern
            .as_mut()
            .unwrap()
            .calls
            .push((signature.slot, argc, self.line));
        let op = if self.chunk.async_slots.contains(&signature.slot) {
            Op::SpawnTask
        } else {
            Op::CallUser
        };

        self.emit_arg(op, ((signature.slot as u32) << 8) | argc);
        Ok(())
    }
}
