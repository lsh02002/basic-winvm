use super::{key, Binding, Compiler, HashMap, Op, Token, UserFunction, LOCAL_SLOT};

impl Compiler {
    // Lambda(param As Type, ...) As Type => expression
    pub(in crate::compiler) fn modern_lambda(&mut self) -> Result<(), String> {
        self.expect(Token::LParen)?;

        // Lambda 매개변수용 임시 스코프 생성
        self.modern.as_mut().unwrap().scopes.push(HashMap::new());

        let mut parameter_types = Vec::new();

        if self.peek() != &Token::RParen {
            loop {
                let Token::Ident(name) = self.advance() else {
                    return Err("Expected lambda parameter name".into());
                };

                self.check_declaration(&name)?;

                if parameter_types.len() >= 255 {
                    return Err("Too many lambda parameters".into());
                }

                if self.peek() != &Token::As {
                    return Err("Lambda parameter requires AS type".into());
                }

                let kind = self.parse_type(&name)?;

                let slot = LOCAL_SLOT | (parameter_types.len() as u32);

                self.insert_binding(
                    &name,
                    Binding {
                        slot,
                        kind,
                        array: false,
                        read_only: true,
                    },
                );

                parameter_types.push(kind);

                if self.peek() != &Token::Comma {
                    break;
                }

                self.advance();
            }
        }

        self.expect(Token::RParen)?;

        if self.peek() != &Token::As {
            return Err("Lambda requires AS return type".into());
        }

        let result_type = self.parse_type("")?;

        // => 기호 처리
        self.expect(Token::Eq)?;
        self.expect(Token::Gt)?;

        // 매개변수 스코프 분리
        let parameters = self.modern.as_mut().unwrap().scopes.pop().unwrap();

        let mut visible = HashMap::new();

        // 전역 스코프를 제외한 지역 스코프 검색
        for scope in self.modern.as_ref().unwrap().scopes.iter().skip(1) {
            for (name, binding) in scope {
                visible.insert(name.clone(), *binding);
            }
        }

        // 배열 및 매개변수에 의해 가려진 변수 제외
        let mut captures: Vec<_> = visible
            .into_iter()
            .filter(|(name, binding)| !binding.array && !parameters.contains_key(name))
            .collect();

        // 캡처 순서를 일정하게 유지
        captures.sort_by(|a, b| a.0.cmp(&b.0));

        if captures.len() + parameter_types.len() > 255 {
            return Err("Too many lambda captures and parameters".into());
        }

        let mut scope = HashMap::new();

        let mut types = Vec::new();

        // 캡처 변수를 숨겨진 매개변수로 등록
        for (i, (name, binding)) in captures.iter().enumerate() {
            types.push(binding.kind);

            scope.insert(
                name.clone(),
                Binding {
                    slot: LOCAL_SLOT | (i as u32),
                    kind: binding.kind,
                    array: false,
                    read_only: true,
                },
            );
        }

        let capture_count = types.len();

        // 실제 매개변수 슬롯 재배치
        for (name, mut binding) in parameters {
            binding.slot = LOCAL_SLOT | ((binding.slot & !LOCAL_SLOT) + (capture_count as u32));

            scope.insert(key(&name), binding);
        }

        types.extend(parameter_types);

        let slot = self.chunk.function_names.len();

        if slot > 0x00ff_ffff {
            return Err("Too many procedures".into());
        }

        self.chunk.function_names.push(format!("@lambda{slot}"));

        self.chunk.closure_captures.insert(slot, capture_count);
        let mut debug_names = vec![String::new(); types.len()];
        for (name, binding) in &scope {
            let local = (binding.slot & !LOCAL_SLOT) as usize;
            if let Some(dest) = debug_names.get_mut(local) {
                *dest = name.clone();
            }
        }
        self.chunk.debug_local_names.insert(slot, debug_names);

        // 일반 실행 흐름에서는 함수 본문 건너뛰기
        let skip = self.emit_arg(Op::Jump, 0);

        let entry = self.address()? as usize;

        self.chunk.functions.push(UserFunction {
            slot,
            entry,

            params: types.clone(),
            local_types: types,

            result_type,

            modern: true,
            returns_value: true,
        });

        self.modern.as_mut().unwrap().scopes.push(scope);

        self.expression(1)?;

        self.emit(Op::ReturnFn);

        self.modern.as_mut().unwrap().scopes.pop();

        let end = self.address()?;

        self.chunk.patch(skip, end);

        for (_, binding) in captures {
            self.emit_arg(Op::GetGlobal, binding.slot);
        }

        // Closure 생성
        self.emit_arg(
            Op::MakeClosure,
            ((slot as u32) << 8) | (capture_count as u32),
        );

        Ok(())
    }

    pub(in crate::compiler) fn modern_call_closure(&mut self, name: &str) -> Result<(), String> {
        // Closure 변수 슬롯 가져오기
        let slot = self.modern_scalar_slot(name)?;

        self.emit_arg(Op::GetGlobal, slot);

        self.expect(Token::LParen)?;

        let mut argc = 0u32;

        // 호출 매개변수 처리
        if self.peek() != &Token::RParen {
            loop {
                if argc == 255 {
                    return Err("Too many closure arguments".into());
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

        // Closure 호출 Opcode 생성
        self.emit_arg(Op::CallClosure, argc);

        Ok(())
    }
}
