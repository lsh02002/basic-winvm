// Variable and array declarations, assignment, typing and storage.
use super::{BasicType, Compiler, Op, Token};

impl Compiler {
    pub(super) fn global(&mut self, name: String) -> Result<u32, String> {
        if self.modern.is_some() {
            return self.modern_scalar_slot(&name);
        }

        if name.starts_with("FN") {
            return Err(format!("{name} is a reserved function name"));
        }
        if crate::builtins::lookup(&name).is_some()
            || crate::string_functions::lookup(&name).is_some()
        {
            return Err(format!("{name} is a reserved builtin name"));
        }
        let name = self.typed_name(&name);
        if let Some(index) = self.globals.get(&name) {
            return Ok(*index);
        }
        let index = u32::try_from(self.chunk.globals.len()).map_err(|_| "too many globals")?;
        self.chunk.globals.push(name.clone());
        self.globals.insert(name, index);
        Ok(index)
    }

    pub(super) fn lvalue(&mut self, name: String) -> Result<(Op, u32), String> {
        if self.peek() == &Token::LParen {
            let slot = self.array_slot(name)?;
            self.array_args()?;

            Ok((Op::SetArray, slot))
        } else {
            let slot = self.writable_global(name)?;

            Ok((Op::SetGlobal, slot))
        }
    }

    pub(super) fn assignment(&mut self, name: String) -> Result<(), String> {
        let name = self.modern_qualified_name(name)?;

        if self.modern.is_some() && self.peek() == &Token::Dot {
            return self.modern_assign_member(name);
        }

        if name == "TIME$" {
            self.expect(Token::Eq)?;
            self.expression(1)?;
            self.emit(Op::SetTime);

            return Ok(());
        }
        let (op, slot) = self.lvalue(name)?;

        self.expect(Token::Eq)?;
        self.expression(1)?;

        self.emit_arg(op, slot);

        Ok(())
    }

    pub(super) fn swap_statement(&mut self) -> Result<(), String> {
        // 첫 번째 변수
        let a = match self.advance() {
            Token::Ident(name) => name,

            _ => {
                return Err("expected variable after SWAP".into());
            }
        };

        self.expect(Token::Comma)?;

        // 두 번째 변수
        let b = match self.advance() {
            Token::Ident(name) => name,

            _ => {
                return Err("expected second variable".into());
            }
        };

        // 두 변수의 자료형 검사
        if self.variable_type(&a) != self.variable_type(&b) {
            return Err("SWAP type mismatch".into());
        }

        let slot_a = self.writable_global(a)?;
        let slot_b = self.writable_global(b)?;

        // 두 변수의 값을 스택에 저장
        self.emit_arg(Op::GetGlobal, slot_a);
        self.emit_arg(Op::GetGlobal, slot_b);

        // 반대 순서로 값 저장
        self.emit_arg(Op::SetGlobal, slot_a);
        self.emit_arg(Op::SetGlobal, slot_b);

        Ok(())
    }

    pub(super) fn array_slot(&mut self, name: String) -> Result<u32, String> {
        if self.modern.is_some() {
            return self.modern_array_slot(&name);
        }

        if name.starts_with("FN") {
            return Err(format!("{name} is a reserved function name"));
        }
        if crate::builtins::lookup(&name).is_some()
            || crate::string_functions::lookup(&name).is_some()
        {
            return Err(format!("{name} is a reserved builtin name"));
        }

        let name = self.typed_name(&name);

        if let Some(index) = self.chunk.arrays.iter().position(|n| n == &name) {
            return Ok(index as u32);
        }

        let index = u32::try_from(self.chunk.arrays.len()).map_err(|_| "too many arrays")?;

        self.chunk.arrays.push(name);

        Ok(index)
    }

    pub(super) fn array_args(&mut self) -> Result<(), String> {
        self.expect(Token::LParen)?;

        let mut count = 0;

        loop {
            self.expression(1)?;

            count += 1;

            if count > 8 {
                return Err("too many array dimensions".into());
            }

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        self.expect(Token::RParen)?;

        // 스택에 차원 개수 저장
        let index = self.chunk.constant(count as f64)?;

        self.emit_arg(Op::Constant, index);

        Ok(())
    }

    pub(super) fn dim_statement(&mut self) -> Result<(), String> {
        if self.modern.is_some() {
            return self.modern_dim();
        }

        loop {
            let name = match self.advance() {
                Token::Ident(name) => name,

                _ => {
                    return Err("expected array name".into());
                }
            };

            let slot = self.array_slot(name)?;

            self.array_args()?;
            self.emit_arg(Op::DimArray, slot);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    pub(super) fn def_type_statement(&mut self, kind: BasicType) -> Result<(), String> {
        // 현재 구현에서는 변수 사용 전에만 선언 허용
        if !self.chunk.globals.is_empty()
            || !self.chunk.arrays.is_empty()
            || !self.chunk.function_names.is_empty()
        {
            return Err("DEF type must precede variable and function use".into());
        }

        loop {
            let start = self.type_letter()?;

            let end = if self.peek() == &Token::Minus {
                self.advance();

                self.type_letter()?
            } else {
                start
            };

            if start > end {
                return Err("invalid DEF type range".into());
            }

            for index in start..=end {
                self.default_types[index] = kind;
            }

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    pub(super) fn variable_type(&self, name: &str) -> BasicType {
        if let Some(binding) = self.modern_binding(name) {
            return binding.kind;
        }

        // 명시적 접미사가 최우선
        if let Some(kind) = BasicType::from_name(name) {
            return kind;
        }

        // Compiler가 생성한 내부 변수
        if name.starts_with('@') {
            return BasicType::Double;
        }

        let first = name
            .as_bytes()
            .first()
            .copied()
            .unwrap_or(b'_')
            .to_ascii_uppercase();

        if first.is_ascii_uppercase() {
            let index = (first - b'A') as usize;

            self.default_types[index]
        } else {
            BasicType::Single
        }
    }

    pub(super) fn typed_name(&self, name: &str) -> String {
        if BasicType::from_name(name).is_some() {
            return name.to_string();
        }

        let kind = self.variable_type(name);

        format!("{}{}", name, kind.suffix())
    }

    pub(super) fn type_letter(&mut self) -> Result<usize, String> {
        match self.advance() {
            Token::Ident(name) => {
                let bytes = name.as_bytes();

                if bytes.len() != 1 || !bytes[0].is_ascii_uppercase() {
                    return Err("expected letter A-Z".into());
                }

                Ok((bytes[0] - b'A') as usize)
            }

            _ => Err("expected letter A-Z".into()),
        }
    }

    pub(super) fn option_statement(&mut self) -> Result<(), String> {
        self.expect(Token::Base)?;

        let base = match self.advance() {
            Token::Number(n) if n == 0.0 => 0,

            Token::Number(n) if n == 1.0 => 1,

            _ => {
                return Err("OPTION BASE must be 0 or 1".into());
            }
        };

        if !self.chunk.arrays.is_empty() {
            return Err("OPTION BASE must precede arrays".into());
        }

        if self.option_base_seen && self.chunk.array_base != base {
            return Err("Duplicate OPTION BASE".into());
        }

        self.chunk.array_base = base;

        self.option_base_seen = true;

        Ok(())
    }

    pub(super) fn writable_global(&mut self, name: String) -> Result<u32, String> {
        if self.modern_binding(&name).is_some_and(|b| b.read_only) {
            return Err(format!("Cannot assign to CONST {name}"));
        }

        self.global(name)
    }
}
