// Structured and legacy block compilation.
use super::{ Compiler, Op, Token, BasicType, StatementSpan, ForLoop, WhileLoop };

impl Compiler {
    pub(super) fn for_statement(&mut self) -> Result<(), String> {
        let name = match self.advance() {
            Token::Ident(name) => name,
            _ => {
                return Err("expected loop variable".into());
            }
        };

        let kind = self.variable_type(&name);
        let name = self.typed_name(&name);

        // ★ 기존 name.ends_with('$') 검사 교체
        if
            matches!(
                kind,
                BasicType::Text |
                    BasicType::Boolean |
                    BasicType::Record(_) |
                    BasicType::Object(_) |
                    BasicType::List |
                    BasicType::Dictionary |
                    BasicType::Closure |
                    BasicType::Task

            )
        {
            return Err("FOR requires a numeric variable".into());
        }

        let var = self.writable_global(name.clone())?;

        // FOR I = expr
        self.expect(Token::Eq)?;
        self.expression(1)?;
        self.emit_arg(Op::SetGlobal, var);

        // TO expr
        self.expect(Token::To)?;
        self.expression(1)?;

        let limit = self.global(format!("@limit{}{}", self.chunk.code.len(), kind.suffix()))?;

        self.emit_arg(Op::SetGlobal, limit);

        // STEP expr (기본값 1)
        if self.peek() == &Token::Step {
            self.advance();
            self.expression(1)?;
        } else {
            let constant = self.chunk.constant(1.0)?;
            self.emit_arg(Op::Constant, constant);
        }

        let step = self.global(format!("@step{}{}", self.chunk.code.len(), kind.suffix()))?;

        self.emit_arg(Op::SetGlobal, step);

        // 루프 조건 검사 위치
        let start = self.address()?;

        self.emit_arg(Op::GetGlobal, var);
        self.emit_arg(Op::GetGlobal, limit);
        self.emit_arg(Op::GetGlobal, step);

        self.emit(Op::ForCheck);

        // 종료 주소는 NEXT에서 패치
        let exit_patch = self.emit_arg(Op::JumpIfFalse, 0);

        self.for_loops.push(ForLoop {
            variable: name,
            var_slot: var,
            step_slot: step,
            start,
            exit_patch,
        });

        Ok(())
    }

    pub(super) fn next_statement(&mut self) -> Result<(), String> {
        // 변수 없는 NEXT
        if self.at_statement_end() {
            return self.close_for(None);
        }

        // NEXT X 또는 NEXT X,Y,Z
        loop {
            let name = match self.advance() {
                Token::Ident(name) => name,

                other => {
                    return Err(format!("expected NEXT variable, got {other:?}"));
                }
            };

            self.close_for(Some(name))?;

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    pub(super) fn while_statement(&mut self) -> Result<(), String> {
        // 조건식의 시작 주소
        let start = self.address()?;

        // WHILE 조건식 컴파일
        self.expression(1)?;

        // 조건이 거짓이면 WEND 다음으로 점프
        let exit_patch = self.emit_arg(Op::JumpIfFalse, 0);

        self.while_loops.push(WhileLoop {
            start,
            exit_patch,
            line: self.line,
        });

        Ok(())
    }

    pub(super) fn wend_statement(&mut self) -> Result<(), String> {
        let info = self.while_loops.pop().ok_or("WEND without WHILE")?;

        // 닫히지 않은 내부 FOR 검사
        if self.for_loops.last().is_some_and(|f| f.start > info.start) {
            return Err("expected NEXT before WEND".into());
        }

        // WHILE 조건식으로 돌아가기
        self.emit_arg(Op::Jump, info.start);

        // 종료 주소 패치
        let exit = self.address()?;
        self.chunk.patch(info.exit_patch, exit);

        Ok(())
    }

    pub(super) fn if_branch(&mut self) -> Result<(), String> {
        // THEN 100 또는 ELSE 200 형태
        if matches!(self.peek(), Token::Number(_)) {
            let target = self.target()?;

            let start = self.chunk.code.len();

            self.jump_to_line(target);

            let end = self.chunk.code.len();

            self.chunk.statements.push(StatementSpan {
                start,
                end,
            });

            if self.peek() == &Token::Colon {
                self.advance();

                self.statement_list()?;
            } else if !self.at_statement_end() {
                return Err("expected statement separator".into());
            }
        } else {
            // THEN PRINT ...
            // THEN IF ...
            // ELSE LET ...
            self.statement_list()?;
        }

        Ok(())
    }

    pub(super) fn if_statement(&mut self) -> Result<(), String> {
        // 조건식 컴파일
        self.expression(1)?;

        self.expect(Token::Then)?;

        // 조건이 거짓일 때 이동할 위치
        let false_patch = self.emit_arg(Op::JumpIfFalse, 0);

        // THEN 내부 문장들 컴파일
        self.if_branch()?;

        if self.peek() == &Token::Else {
            self.advance();

            // THEN 실행 완료 후 ELSE 건너뛰기
            let end_patch = self.emit_arg(Op::Jump, 0);

            // ELSE 시작 주소 설정
            let else_address = self.address()?;

            self.chunk.patch(false_patch, else_address);

            // ELSE 내부 문장들 컴파일
            self.if_branch()?;

            // IF 전체 종료 주소
            let end_address = self.address()?;

            self.chunk.patch(end_patch, end_address);
        } else {
            // ELSE가 없으면 IF 전체 종료 지점으로 이동
            let end_address = self.address()?;

            self.chunk.patch(false_patch, end_address);
        }

        Ok(())
    }

    pub(super) fn close_for(&mut self, name: Option<String>) -> Result<(), String> {
        let info = self.for_loops.pop().ok_or("NEXT without FOR")?;

        // 내부 WHILE이 닫혔는지 검사
        if self.while_loops.last().is_some_and(|w| w.start > info.start) {
            return Err("expected WEND before NEXT".into());
        }

        // 변수 이름 검사
        if let Some(name) = name {
            let name = self.typed_name(&name);

            if name != info.variable {
                return Err(format!("expected NEXT {}, got NEXT {}", info.variable, name));
            }
        }

        // I = I + STEP
        self.emit_arg(Op::GetGlobal, info.var_slot);

        self.emit_arg(Op::GetGlobal, info.step_slot);

        self.emit(Op::Add);

        self.emit_arg(Op::SetGlobal, info.var_slot);

        // FOR 반복 조건 검사 위치로 이동
        self.emit_arg(Op::Jump, info.start);

        // FOR 종료 주소 패치
        let exit = self.address()?;

        self.chunk.patch(info.exit_patch, exit);

        Ok(())
    }
}
