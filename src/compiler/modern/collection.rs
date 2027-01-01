use super::{ BasicType, Compiler, Op, Token };

impl Compiler {
    pub(super) fn modern_new_collection(&mut self, name: &str) -> Result<(), String> {
        if self.peek() == &Token::LParen {
            self.advance();
            self.expect(Token::RParen)?;
        }

        self.emit_arg(Op::NewCollection, u32::from(name == "DICTIONARY"));

        Ok(())
    }

    pub(super) fn modern_collection_call(
        &mut self,
        name: &str,
        kind: BasicType,
        statement: bool
    ) -> Result<(), String> {
        self.expect(Token::Dot)?;

        let method = match self.advance() {
            Token::Ident(name) => name,
            Token::Get => "GET".into(),
            Token::Set => "SET".into(),

            other => {
                return Err(format!("Expected collection method, got {other:?}"));
            }
        };

        // Opcode, 매개변수 개수, 반환값 여부
        let (op, argc, returns) = match (kind, method.as_str()) {
            (BasicType::List, "ADD") => { (Op::ListAdd, 1, false) }

            (BasicType::Dictionary, "ADD") => { (Op::DictionaryAdd, 2, false) }

            (BasicType::List, "INSERT") => { (Op::ListInsert, 2, false) }

            (BasicType::List, "CONTAINS") => { (Op::ListContains, 1, true) }

            (BasicType::Dictionary, "CONTAINSKEY") => { (Op::DictionaryContainsKey, 1, true) }

            (_, "GET") => { (Op::CollectionGet, 1, true) }

            (_, "SET") => { (Op::CollectionSet, 2, false) }

            (_, "REMOVE") => { (Op::CollectionRemove, 1, false) }

            (_, "COUNT") => { (Op::CollectionCount, 0, true) }

            (_, "CLEAR") => { (Op::CollectionClear, 0, false) }

            _ => {
                return Err(format!("Unknown {kind:?} method {method}"));
            }
        };

        // Sub / Function 사용 방식 검사
        if returns == statement {
            return Err(
                if returns {
                    "Collection function must be used in an expression".into()
                } else {
                    "Collection mutator must be invoked with CALL".into()
                }
            );
        }

        // 컬렉션 참조를 스택에 추가
        let slot = self.modern_scalar_slot(name)?;

        self.emit_arg(Op::GetGlobal, slot);

        // 매개변수 컴파일
        self.expect(Token::LParen)?;

        for i in 0..argc {
            if i > 0 {
                self.expect(Token::Comma)?;
            }

            self.expression(1)?;
        }

        self.expect(Token::RParen)?;

        self.emit(op);

        Ok(())
    }
}
