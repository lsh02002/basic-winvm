// Built-in and legacy user-defined function compilation.
use super::{Compiler, Op, Token, UserFunction, FUNCTIONS, HashMap};

impl Compiler {
    pub(super) fn string_function(&mut self, id: usize) -> Result<(), String> {
        let (name, min, max) = FUNCTIONS[id];

        let mut argc = 0usize;

        if self.peek() == &Token::LParen {
            self.advance();

            if self.peek() != &Token::RParen {
                loop {
                    if argc >= max {
                        return Err(format!("Too many arguments for {name}"));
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
        } else if min != 0 {
            return Err(format!("Expected '(' after {name}"));
        }

        if argc < min || argc > max {
            return Err(format!("Wrong number of arguments for {name}"));
        }

        // 상위 비트: 함수 ID
        // 하위 8비트: 인자 개수
        let operand = ((id as u32) << 8) | (argc as u32);

        self.emit_arg(Op::CallString, operand);

        Ok(())
    }

    pub(super) fn builtin_function(&mut self, id: usize) -> Result<(), String> {
        let (name, min, max) = crate::builtins::FUNCTIONS[id];

        let mut argc = 0usize;

        if self.peek() == &Token::LParen {
            self.advance();

            if self.peek() != &Token::RParen {
                loop {
                    if argc >= max {
                        return Err(format!("Too many arguments for {name}"));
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
        } else if min != 0 {
            return Err(format!("Expected '(' after {name}"));
        }

        if argc < min || argc > max {
            return Err(format!("Wrong number of arguments for {name}"));
        }

        let operand = ((id as u32) << 8) | (argc as u32);

        self.emit_arg(Op::CallBuiltin, operand);

        Ok(())
    }

    pub(super) fn def_fn_statement(&mut self) -> Result<(), String> {
        let name = match self.advance() {
            Token::Ident(name) if name.starts_with("FN") => name,

            other => {
                return Err(format!("expected function name, got {other:?}"));
            }
        };

        let slot = self.function_slot(&name)?;
        let result_type = self.variable_type(&name[2..]);

        let mut params = HashMap::new();
        let mut param_types = Vec::new();

        // 매개변수 목록
        if self.peek() == &Token::LParen {
            self.advance();

            if self.peek() != &Token::RParen {
                loop {
                    let param = match self.advance() {
                        Token::Ident(name) => name,

                        other => {
                            return Err(format!("expected parameter, got {other:?}"));
                        }
                    };

                    let param = self.typed_name(&param);
                    let kind = self.variable_type(&param);

                    let index = param_types.len();

                    if index >= 255 {
                        return Err("too many parameters".into());
                    }

                    if params.insert(param.clone(), index as u32).is_some() {
                        return Err(format!("duplicate parameter {param}"));
                    }

                    param_types.push(kind);

                    if self.peek() != &Token::Comma {
                        break;
                    }

                    self.advance();
                }
            }

            self.expect(Token::RParen)?;
        }

        self.expect(Token::Eq)?;

        let definition = u32
            ::try_from(self.chunk.functions.len())
            .map_err(|_| "too many function definitions")?;

        // DEF FN 실행 시 함수 활성화
        self.emit_arg(Op::DefineFn, definition);

        // 일반 실행에서는 함수 본문을 건너뜀
        let skip = self.emit_arg(Op::Jump, 0);

        let entry = self.address()? as usize;

        self.chunk.functions.push(UserFunction {
            slot,
            entry,
            local_types: param_types.clone(),
            params: param_types,
            result_type,
            modern: false,
            returns_value: true,
        });

        // 함수 내부의 지역 매개변수 활성화
        self.fn_params = Some(params);

        let result = self.expression(1);

        self.fn_params = None;

        result?;

        self.emit(Op::ReturnFn);

        let end = self.address()?;

        self.chunk.patch(skip, end);

        Ok(())
    }

    pub(super) fn function_slot(&mut self, name: &str) -> Result<usize, String> {
        let raw = name
            .strip_prefix("FN")
            .filter(|s| !s.is_empty())
            .ok_or("expected FN function name")?;

        let name = format!("FN{}", self.typed_name(raw));

        if let Some(index) = self.chunk.function_names.iter().position(|n| n == &name) {
            return Ok(index);
        }

        let index = self.chunk.function_names.len();

        if index > 0x00ff_ffff {
            return Err("too many functions".into());
        }

        self.chunk.function_names.push(name);

        Ok(index)
    }

    pub(super) fn user_function_call(&mut self, name: &str) -> Result<(), String> {
        let slot = self.function_slot(name)?;

        let mut argc = 0u32;

        if self.peek() == &Token::LParen {
            self.advance();

            if self.peek() != &Token::RParen {
                loop {
                    if argc >= 255 {
                        return Err("too many arguments".into());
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
        }

        let operand = ((slot as u32) << 8) | argc;

        self.emit_arg(Op::CallUser, operand);

        Ok(())
    }

    pub(super) fn local_slot(&self, name: &str) -> Option<u32> {
        let name = self.typed_name(name);

        self.fn_params.as_ref()?.get(&name).copied()
    }
}
