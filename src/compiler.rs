mod modern;

use std::collections::{ BTreeMap, HashMap };
use crate::{ chunk::{ Chunk, Op }, scanner::{ scan_legacy, Token } };
use crate::value::{ Value, BasicType };
use crate::string_functions::{ FUNCTIONS };
use crate::chunk::StatementSpan;
use crate::chunk::UserFunction;

use modern::Modern;
pub use modern::compile;

mod modules;
pub use modules::compile_file;

pub fn compile_legacy(source: &str) -> Result<Chunk, String> {
    // Classic BASIC runs in numeric line order, not physical file order.
    let mut program = BTreeMap::new();

    for (physical, raw) in source.lines().enumerate() {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let digits = raw
            .bytes()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits == 0 {
            return Err(format!("source line {}: expected BASIC line number", physical + 1));
        }
        if
            raw
                .as_bytes()
                .get(digits)
                .is_some_and(|b| !b.is_ascii_whitespace())
        {
            return Err(format!("source line {}: expected space after line number", physical + 1));
        }
        let label = raw[..digits]
            .parse::<u32>()
            .map_err(|_| format!("source line {}: invalid BASIC line number", physical + 1))?;
        if program.insert(label, raw[digits..].trim()).is_some() {
            return Err(format!("duplicate BASIC line {label}"));
        }
    }

    let mut compiler = Compiler::default();

    compiler.chunk.source_lines = program
        .iter()
        .map(|(&line, &stmt)| { (line, stmt.to_string()) })
        .collect();

    for (line, stmt) in program {
        compiler.line = line;
        let address = compiler.address()?;
        compiler.labels.insert(line, address);
        // BASIC 행 번호에 해당하는 DATA 시작 위치
        compiler.data_labels.insert(line, compiler.chunk.data.len());
        compiler.tokens = scan_legacy(stmt).map_err(|e| format!("line {line}: {e}"))?;
        compiler.pos = 0;
        compiler.compile_line().map_err(|e| format!("line {line}: {e}"))?;
    }

    if !compiler.for_loops.is_empty() {
        return Err("FOR without NEXT".into());
    }

    if let Some(info) = compiler.while_loops.last() {
        return Err(format!("line {}: WHILE without WEND", info.line));
    }

    // Empty programs, comment-only tail lines, and fallthrough stop here.
    compiler.emit(Op::Halt);

    for fix in &compiler.fixups {
        let address = *compiler.labels
            .get(&fix.target)
            .ok_or_else(|| format!("line {}: undefined target {}", fix.line, fix.target))?;
        compiler.chunk.patch(fix.operand, address);
    }

    compiler.chunk.line_addresses = compiler.labels.clone();
    compiler.chunk.statements.sort_by_key(|s| s.start);

    for fix in &compiler.restore_fixups {
        let index = *compiler.data_labels
            .get(&fix.target)
            .ok_or_else(|| {
                format!("line {}: undefined RESTORE target {}", fix.line, fix.target)
            })?;

        let index = u32::try_from(index).map_err(|_| "too many DATA entries")?;

        compiler.chunk.patch(fix.operand, index);
    }

    Ok(compiler.chunk)
}

struct Fixup {
    operand: usize,
    target: u32,
    line: u32,
}

struct ForLoop {
    variable: String,
    var_slot: u32,
    step_slot: u32,
    start: u32,
    exit_patch: usize,
}

struct WhileLoop {
    start: u32,
    exit_patch: usize,
    line: u32,
}

#[derive(Default)]
struct Compiler {
    chunk: Chunk,
    globals: HashMap<String, u32>,
    labels: HashMap<u32, u32>,
    fixups: Vec<Fixup>,
    tokens: Vec<Token>,
    pos: usize,
    line: u32,
    for_loops: Vec<ForLoop>,
    while_loops: Vec<WhileLoop>,
    data_labels: HashMap<u32, usize>,
    restore_fixups: Vec<Fixup>,
    default_types: [BasicType; 26],
    option_base_seen: bool,
    fn_params: Option<HashMap<String, u32>>,
    modern: Option<Modern>,
}

impl Compiler {
    fn address(&self) -> Result<u32, String> {
        u32::try_from(self.chunk.code.len()).map_err(|_| "program too large".into())
    }

    fn emit(&mut self, op: Op) {
        self.chunk.emit(op, self.line);
    }

    fn emit_arg(&mut self, op: Op, arg: u32) -> usize {
        let (op, arg) = if (arg & modern::LOCAL_SLOT) != 0 {
            match op {
                Op::GetGlobal => (Op::GetLocal, arg & !modern::LOCAL_SLOT),
                Op::SetGlobal => (Op::SetLocal, arg & !modern::LOCAL_SLOT),
                _ => (op, arg),
            }
        } else {
            (op, arg)
        };

        self.chunk.emit_arg(op, arg, self.line)
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if token != Token::Eof {
            self.pos += 1;
        }
        token
    }

    fn expect(&mut self, wanted: Token) -> Result<(), String> {
        let got = self.advance();
        if got == wanted {
            Ok(())
        } else {
            Err(format!("expected {wanted:?}, got {got:?}"))
        }
    }

    fn global(&mut self, name: String) -> Result<u32, String> {
        if self.modern.is_some() {
            return self.modern_scalar_slot(&name);
        }

        if name.starts_with("FN") {
            return Err(format!("{name} is a reserved function name"));
        }
        if
            crate::builtins::lookup(&name).is_some() ||
            crate::string_functions::lookup(&name).is_some()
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

    fn target(&mut self) -> Result<u32, String> {
        match self.advance() {
            Token::Number(n) if n.fract() == 0.0 && n >= 0.0 && n <= (u32::MAX as f64) =>
                Ok(n as u32),
            other => Err(format!("expected integer line number, got {other:?}")),
        }
    }

    fn jump_to_line(&mut self, target: u32) {
        self.emit_line_target(Op::Jump, target);
    }

    fn lvalue(&mut self, name: String) -> Result<(Op, u32), String> {
        if self.peek() == &Token::LParen {
            let slot = self.array_slot(name)?;
            self.array_args()?;

            Ok((Op::SetArray, slot))
        } else {
            let slot = self.writable_global(name)?;

            Ok((Op::SetGlobal, slot))
        }
    }

    fn assignment(&mut self, name: String) -> Result<(), String> {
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

    fn for_statement(&mut self) -> Result<(), String> {
        let name = match self.advance() {
            Token::Ident(name) => name,
            _ => {
                return Err("expected loop variable".into());
            }
        };

        let kind = self.variable_type(&name);
        let name = self.typed_name(&name);

        // ★ 기존 name.ends_with('$') 검사 교체
        if matches!(kind, BasicType::Text | BasicType::Boolean | BasicType::Record(_)) {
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

    fn next_statement(&mut self) -> Result<(), String> {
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

    fn while_statement(&mut self) -> Result<(), String> {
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

    fn wend_statement(&mut self) -> Result<(), String> {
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

    fn list_statement(&mut self) -> Result<(), String> {
        let (start, end) = match self.peek() {
            // LIST
            Token::Eof | Token::Colon | Token::Else => { (0, u32::MAX) }

            // LIST -100
            Token::Minus => {
                self.advance();

                let end = self.target()?;
                (0, end)
            }

            // LIST 100 또는 LIST 100-200
            Token::Number(_) => {
                let start = self.target()?;

                if self.peek() == &Token::Minus {
                    self.advance();

                    if self.at_statement_end() {
                        // LIST 100-
                        (start, u32::MAX)
                    } else {
                        // LIST 100-200
                        let end = self.target()?;
                        (start, end)
                    }
                } else {
                    // LIST 100
                    (start, start)
                }
            }

            _ => {
                return Err("invalid LIST range".into());
            }
        };

        if start > end {
            return Err("invalid LIST range".into());
        }

        let first = self.chunk.constant(start as f64)?;
        let last = self.chunk.constant(end as f64)?;

        self.emit_arg(Op::Constant, first);
        self.emit_arg(Op::Constant, last);

        self.emit(Op::List);

        Ok(())
    }

    fn print_using_statement(&mut self) -> Result<(), String> {
        use Token::*;

        self.expect(Using)?;
        // 출력 형식 문자열
        self.expression(1)?;
        self.expect(Semicolon)?;

        let mut argc = 0u32;
        let mut newline = true;

        loop {
            // 출력할 값
            self.expression(1)?;
            argc += 1;

            match self.peek() {
                Semicolon | Comma => {
                    self.advance();
                    if self.at_statement_end() {
                        newline = false;
                        break;
                    }
                }
                Eof | Colon | Else => {
                    break;
                }
                _ => {
                    return Err("expected PRINT USING separator".into());
                }
            }
        }

        let operand = (argc << 1) | (newline as u32);

        self.emit_arg(Op::PrintUsing, operand);

        Ok(())
    }

    fn print_statement(&mut self) -> Result<(), String> {
        use Token::*;

        if self.peek() == &Token::Using {
            return self.print_using_statement();
        }

        if self.peek() == &Token::Hash {
            return self.file_print_statement(false);
        }

        // 단독 PRINT는 빈 줄 출력
        if self.at_statement_end() {
            self.emit(Op::PrintNewline);
            return Ok(());
        }

        loop {
            let formatting = match self.peek() {
                Tab | Spc => {
                    let token = self.advance();

                    self.expect(LParen)?;
                    self.expression(1)?;
                    self.expect(RParen)?;

                    let op = if token == Tab { Op::PrintTab } else { Op::PrintSpc };

                    self.emit(op);
                    true
                }

                _ => {
                    self.expression(1)?;
                    self.emit(Op::PrintSemi);
                    false
                }
            };

            match self.peek() {
                Comma => {
                    self.advance();
                    self.emit(Op::PrintZone);

                    if self.at_statement_end() {
                        return Ok(());
                    }
                }

                Semicolon => {
                    self.advance();

                    if self.at_statement_end() {
                        return Ok(());
                    }
                }

                Eof | Colon | Else => {
                    if !formatting {
                        self.emit(Op::PrintNewline);
                    }

                    return Ok(());
                }

                // PRINT "A" TAB(10) "B" 허용
                Tab | Spc => {}

                // TAB/SPC 뒤의 세미콜론 생략 허용
                _ if formatting => {}

                _ => {
                    return Err("expected PRINT separator".into());
                }
            }
        }
    }

    fn locate_statement(&mut self) -> Result<(), String> {
        let mut mask = 0u32;

        for index in 0..3 {
            if self.at_statement_end() {
                break;
            }

            // 쉼표가 바로 나오면 해당 인자 생략
            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }

            if self.peek() == &Token::Comma {
                if index == 2 {
                    return Err("too many LOCATE arguments".into());
                }

                self.advance();
            } else {
                break;
            }
        }

        self.emit_arg(Op::Locate, mask);

        Ok(())
    }

    fn color_statement(&mut self) -> Result<(), String> {
        let mut mask = 0u32;

        for index in 0..2 {
            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }

            if self.peek() == &Token::Comma {
                if index == 1 {
                    return Err("too many COLOR arguments".into());
                }

                self.advance();
            } else {
                break;
            }
        }

        self.emit_arg(Op::Color, mask);

        Ok(())
    }

    fn swap_statement(&mut self) -> Result<(), String> {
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

    fn data_statement(&mut self) -> Result<(), String> {
        loop {
            let value = match self.advance() {
                Token::Number(n) => { Value::Number(n) }
                Token::StringLit(s) => { Value::Text(s) }
                Token::Minus => {
                    match self.advance() {
                        Token::Number(n) => { Value::Number(-n) }

                        _ => {
                            return Err("expected number after '-'".into());
                        }
                    }
                }
                Token::Plus => {
                    match self.advance() {
                        Token::Number(n) => { Value::Number(n) }

                        _ => {
                            return Err("expected number after '+'".into());
                        }
                    }
                }
                Token::True if self.modern.is_some() => { Value::Boolean(true) }
                Token::False if self.modern.is_some() => { Value::Boolean(false) }
                _ => {
                    return Err("expected DATA value".into());
                }
            };

            self.chunk.data.push(value);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    fn read_statement(&mut self) -> Result<(), String> {
        loop {
            let name = match self.advance() {
                Token::Ident(name) => name,

                _ => {
                    return Err("expected variable after READ".into());
                }
            };

            let (store, slot) = self.lvalue(name)?;

            self.emit(Op::ReadData);
            self.emit_arg(store, slot);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    fn array_slot(&mut self, name: String) -> Result<u32, String> {
        if self.modern.is_some() {
            return self.modern_array_slot(&name);
        }

        if name.starts_with("FN") {
            return Err(format!("{name} is a reserved function name"));
        }
        if
            crate::builtins::lookup(&name).is_some() ||
            crate::string_functions::lookup(&name).is_some()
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

    fn array_args(&mut self) -> Result<(), String> {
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

    fn dim_statement(&mut self) -> Result<(), String> {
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

    fn on_statement(&mut self) -> Result<(), String> {
        if self.peek() == &Token::Key {
            self.advance();

            self.key_number_expr()?;
            self.expect(Token::Gosub)?;

            let target = self.target()?;

            if target == 0 {
                self.emit(Op::ClearKeyHandler);
            } else {
                self.emit_line_target(Op::OnKeyGosub, target);
            }

            return Ok(());
        }

        if self.peek() == &Token::Error {
            self.advance();
            self.expect(Token::Goto)?;

            let target = self.target()?;

            if target == 0 {
                self.emit(Op::ClearErrorHandler);
            } else {
                self.emit_line_target(Op::SetErrorHandler, target);
            }

            return Ok(());
        }

        // ON expression GOTO
        self.expression(1)?;

        let op = match self.advance() {
            Token::Goto => Op::OnGoto,
            Token::Gosub => Op::OnGosub,

            other => {
                return Err(format!("expected GOTO or GOSUB, got {other:?}"));
            }
        };

        let mut targets = Vec::new();

        loop {
            targets.push(self.target()?);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        if targets.len() > 255 {
            return Err("too many ON GOTO targets".into());
        }

        let index = u32::try_from(self.chunk.on_tables.len()).map_err(|_| "too many jump tables")?;

        self.chunk.on_tables.push((self.line, targets));

        self.emit_arg(op, index);

        Ok(())
    }

    fn emit_line_target(&mut self, op: Op, target: u32) {
        let operand = self.emit_arg(op, 0);

        self.fixups.push(Fixup {
            operand,
            target,
            line: self.line,
        });
    }

    fn resume_statement(&mut self) -> Result<(), String> {
        match self.peek().clone() {
            Token::Eof | Token::Colon | Token::Else => {
                self.emit(Op::Resume);
            }

            Token::Next => {
                self.advance();
                self.emit(Op::ResumeNext);
            }

            Token::Number(_) => {
                let target = self.target()?;

                if target == 0 {
                    self.emit(Op::Resume);
                } else {
                    self.emit_line_target(Op::ResumeAt, target);
                }
            }

            other => {
                return Err(format!("invalid RESUME target: {other:?}"));
            }
        }

        Ok(())
    }

    fn key_number_expr(&mut self) -> Result<(), String> {
        self.expect(Token::LParen)?;
        self.expression(1)?;
        self.expect(Token::RParen)?;

        Ok(())
    }

    fn key_statement(&mut self) -> Result<(), String> {
        // KEY ON / KEY OFF : 기능 키 표시
        if self.peek() == &Token::On || self.peek() == &Token::Off {
            let enabled = self.advance() == Token::On;
            self.emit_arg(Op::KeyDisplay, enabled as u32);
            return Ok(());
        }

        // KEY(번호) ON/OFF/STOP
        if self.peek() == &Token::LParen {
            self.key_number_expr()?;

            let op = match self.advance() {
                Token::On => Op::KeyOn,
                Token::Off => Op::KeyOff,
                Token::Stop => Op::KeyStop,

                other => {
                    return Err(format!("expected ON, OFF or STOP, got {other:?}"));
                }
            };
            self.emit(op);

            return Ok(());
        }

        // KEY 번호, 문자열
        self.expression(1)?;
        self.expect(Token::Comma)?;
        self.expression(1)?;
        self.emit(Op::KeyDefine);

        Ok(())
    }

    fn string_function(&mut self, id: usize) -> Result<(), String> {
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

    fn builtin_function(&mut self, id: usize) -> Result<(), String> {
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

    fn randomize_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            // 인자가 없으면 시스템 시간 사용
            self.emit_arg(Op::Randomize, 0);
        } else {
            self.expression(1)?;

            self.emit_arg(Op::Randomize, 1);
        }

        Ok(())
    }

    fn statement_list(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                Token::Eof | Token::Else => {
                    break;
                }

                // 콜론 건너뛰기
                Token::Colon => {
                    self.advance();
                }

                _ => {
                    self.statement()?;

                    if self.peek() == &Token::Colon {
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
        }

        Ok(())
    }

    fn compile_line(&mut self) -> Result<(), String> {
        self.statement_list()?;
        self.expect(Token::Eof)?;
        Ok(())
    }

    fn if_branch(&mut self) -> Result<(), String> {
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

    fn if_statement(&mut self) -> Result<(), String> {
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

    fn def_type_statement(&mut self, kind: BasicType) -> Result<(), String> {
        // 현재 구현에서는 변수 사용 전에만 선언 허용
        if
            !self.chunk.globals.is_empty() ||
            !self.chunk.arrays.is_empty() ||
            !self.chunk.function_names.is_empty()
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

    fn def_fn_statement(&mut self) -> Result<(), String> {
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

    fn poke_statement(&mut self) -> Result<(), String> {
        // 메모리 주소
        self.expression(1)?;

        self.expect(Token::Comma)?;

        // 저장할 값
        self.expression(1)?;

        self.emit(Op::Poke);

        Ok(())
    }

    fn def_seg_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit_arg(Op::DefSeg, 0);

            return Ok(());
        }

        self.expect(Token::Eq)?;

        self.expression(1)?;

        self.emit_arg(Op::DefSeg, 1);

        Ok(())
    }

    fn play_statement(&mut self) -> Result<(), String> {
        self.expression(1)?;
        self.emit(Op::PlayMusic);

        Ok(())
    }

    fn sound_statement(&mut self) -> Result<(), String> {
        // 주파수
        self.expression(1)?;
        self.expect(Token::Comma)?;
        // 재생 시간
        self.expression(1)?;
        self.emit(Op::Sound);

        Ok(())
    }

    fn at_statement_end(&self) -> bool {
        matches!(self.peek(), Token::Eof | Token::Colon | Token::Else)
    }

    fn close_for(&mut self, name: Option<String>) -> Result<(), String> {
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

    fn restore_statement(&mut self) -> Result<(), String> {
        // RESTORE
        if self.at_statement_end() {
            self.emit_arg(Op::RestoreData, 0);

            return Ok(());
        }

        // RESTORE 8000
        let target = self.target()?;

        let operand = self.emit_arg(Op::RestoreData, 0);

        self.restore_fixups.push(Fixup {
            operand,
            target,
            line: self.line,
        });

        Ok(())
    }

    fn variable_type(&self, name: &str) -> BasicType {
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

        let first = name.as_bytes().first().copied().unwrap_or(b'_').to_ascii_uppercase();

        if first.is_ascii_uppercase() {
            let index = (first - b'A') as usize;

            self.default_types[index]
        } else {
            BasicType::Single
        }
    }

    fn typed_name(&self, name: &str) -> String {
        if BasicType::from_name(name).is_some() {
            return name.to_string();
        }

        let kind = self.variable_type(name);

        format!("{}{}", name, kind.suffix())
    }

    fn type_letter(&mut self) -> Result<usize, String> {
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

    fn option_statement(&mut self) -> Result<(), String> {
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

    fn function_slot(&mut self, name: &str) -> Result<usize, String> {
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

    fn user_function_call(&mut self, name: &str) -> Result<(), String> {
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

    fn local_slot(&self, name: &str) -> Option<u32> {
        let name = self.typed_name(name);

        self.fn_params.as_ref()?.get(&name).copied()
    }

    fn screen_statement(&mut self) -> Result<(), String> {
        let mut mask = 1u32;

        // SCREEN mode
        self.expression(1)?;

        // color switch, active page, visible page
        for index in 1..4 {
            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();

            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }
        }

        self.emit_arg(Op::Screen, mask);

        Ok(())
    }

    fn raw_xy(&mut self) -> Result<(), String> {
        self.expect(Token::LParen)?;
        self.expression(1)?;
        self.expect(Token::Comma)?;
        self.expression(1)?;
        self.expect(Token::RParen)?;

        Ok(())
    }

    fn graphics_xy(&mut self) -> Result<(), String> {
        self.graphics_xy_from(false)
    }

    fn graphics_xy_from(&mut self, previous: bool) -> Result<(), String> {
        let mut flags = 0u32;

        if self.peek() == &Token::Step {
            self.advance();

            flags |= 1;
        }

        if previous {
            flags |= 2;
        }

        self.raw_xy()?;
        self.emit_arg(Op::MapCoord, flags);

        Ok(())
    }

    fn pixel_statement(&mut self, op: Op) -> Result<(), String> {
        self.graphics_xy()?;

        let mut has_color = 0;

        if self.peek() == &Token::Comma {
            self.advance();

            self.expression(1)?;

            has_color = 1;
        }

        self.emit_arg(op, has_color);

        Ok(())
    }

    fn line_statement(&mut self) -> Result<(), String> {
        let mut flags = 0u32;

        // 시작점 생략 여부
        if self.peek() == &Token::Minus {
            flags |= 8;
        } else {
            self.graphics_xy()?;
        }

        self.expect(Token::Minus)?;
        self.graphics_xy_from((flags & 8) == 0)?;

        // 색상
        if self.peek() == &Token::Comma {
            self.advance();

            if !self.at_statement_end() && self.peek() != &Token::Comma {
                self.expression(1)?;

                flags |= 1;
            }

            // B 또는 BF
            if self.peek() == &Token::Comma {
                self.advance();

                if !self.at_statement_end() && self.peek() != &Token::Comma {
                    match self.advance() {
                        Token::Ident(name) if name == "B" => {
                            flags |= 2;
                        }

                        Token::Ident(name) if name == "BF" => {
                            flags |= 4;
                        }

                        other => {
                            return Err(format!("expected B or BF, got {other:?}"));
                        }
                    }
                }

                // 스타일 마스크
                if self.peek() == &Token::Comma {
                    self.advance();

                    if (flags & 4) != 0 {
                        return Err("BF cannot use line style".into());
                    }

                    self.expression(1)?;

                    flags |= 16;
                }
            }
        }

        self.emit_arg(Op::Line, flags);

        Ok(())
    }

    fn circle_statement(&mut self) -> Result<(), String> {
        self.graphics_xy()?;
        self.expect(Token::Comma)?;
        self.expression(1)?;

        let mut mask = 0u32;

        // color, start, end, aspect
        for index in 0..4 {
            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();

            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }
        }

        self.emit_arg(Op::Circle, mask);

        Ok(())
    }

    fn paint_statement(&mut self) -> Result<(), String> {
        self.graphics_xy()?;

        let mut mask = 0u32;

        for index in 0..2 {
            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();

            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                mask |= 1 << index;
            }
        }

        self.emit_arg(Op::Paint, mask);

        Ok(())
    }

    fn pcopy_statement(&mut self) -> Result<(), String> {
        // 원본 페이지
        self.expression(1)?;
        self.expect(Token::Comma)?;
        // 대상 페이지
        self.expression(1)?;
        self.emit(Op::Pcopy);

        Ok(())
    }

    fn sprite_array(&mut self) -> Result<u32, String> {
        let name = match self.advance() {
            Token::Ident(name) => name,

            other => {
                return Err(format!("expected sprite array, got {other:?}"));
            }
        };

        let slot = self.array_slot(name)?;

        if slot > 0x0fff_ffff {
            return Err("too many arrays".into());
        }

        let indexed = if self.peek() == &Token::LParen {
            self.array_args()?;

            true
        } else {
            false
        };

        let operand = (slot << 4) | (if indexed { 8 } else { 0 });

        Ok(operand)
    }

    fn get_sprite_statement(&mut self) -> Result<(), String> {
        self.graphics_xy()?;
        self.expect(Token::Minus)?;
        self.graphics_xy_from(true)?;
        self.expect(Token::Comma)?;

        let operand = self.sprite_array()?;

        self.emit_arg(Op::GetSprite, operand);

        Ok(())
    }

    fn put_sprite_statement(&mut self) -> Result<(), String> {
        self.graphics_xy()?;

        self.expect(Token::Comma)?;

        let operand = self.sprite_array()?;

        // 기본값 XOR
        let mut mode = 4u32;

        if self.peek() == &Token::Comma {
            self.advance();

            mode = match self.advance() {
                Token::Pset => 0,
                Token::Preset => 1,
                Token::And => 2,
                Token::Or => 3,
                Token::Xor => 4,

                other => {
                    return Err(format!("invalid PUT mode: {other:?}"));
                }
            };
        }

        self.emit_arg(Op::PutSprite, operand | mode);

        Ok(())
    }

    fn palette_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit_arg(Op::Palette, 0);

            return Ok(());
        }

        self.expression(1)?;
        self.expect(Token::Comma)?;
        self.expression(1)?;
        self.emit_arg(Op::Palette, 1);

        Ok(())
    }

    fn view_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit_arg(Op::SetView, 0);

            return Ok(());
        }

        let mut flags = 1u32;

        if self.peek() == &Token::Screen {
            self.advance();

            flags |= 2;
        }

        self.raw_xy()?;
        self.expect(Token::Minus)?;
        self.raw_xy()?;

        for index in 0..2 {
            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();

            if self.at_statement_end() {
                break;
            }

            if self.peek() != &Token::Comma {
                self.expression(1)?;

                flags |= 1 << (index + 2);
            }
        }

        self.emit_arg(Op::SetView, flags);

        Ok(())
    }

    fn window_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit_arg(Op::SetWindow, 0);

            return Ok(());
        }

        let mut flags = 1u32;

        if self.peek() == &Token::Screen {
            self.advance();

            flags |= 2;
        }

        self.raw_xy()?;
        self.expect(Token::Minus)?;
        self.raw_xy()?;
        self.emit_arg(Op::SetWindow, flags);

        Ok(())
    }

    fn open_statement(&mut self) -> Result<(), String> {
        self.expression(1)?;

        // 예전 방식: OPEN "I", #1, "DATA.TXT"
        if self.peek() == &Token::Comma {
            self.advance();

            if self.peek() == &Token::Hash {
                self.advance();
            }

            self.expression(1)?;

            self.expect(Token::Comma)?;

            self.expression(1)?;

            self.emit_arg(Op::OpenFile, 3);

            return Ok(());
        }

        // OPEN "DATA.TXT" FOR INPUT AS #1
        self.expect(Token::For)?;

        let mode = match self.advance() {
            Token::Input => 0,
            Token::Output => 1,
            Token::Append => 2,

            other => {
                return Err(format!("invalid OPEN mode: {other:?}"));
            }
        };

        self.expect(Token::As)?;

        if self.peek() == &Token::Hash {
            self.advance();
        }

        self.expression(1)?;

        self.emit_arg(Op::OpenFile, mode);

        Ok(())
    }

    fn close_statement(&mut self) -> Result<(), String> {
        if self.at_statement_end() {
            self.emit(Op::CloseAll);

            return Ok(());
        }

        loop {
            if self.peek() == &Token::Hash {
                self.advance();
            }

            self.expression(1)?;

            self.emit(Op::CloseFile);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        Ok(())
    }

    fn file_print_statement(&mut self, csv: bool) -> Result<(), String> {
        self.expect(Token::Hash)?;

        // 파일 번호
        self.expression(1)?;

        if self.at_statement_end() {
            self.emit_arg(Op::FileFinish, 1);

            return Ok(());
        }

        self.expect(Token::Comma)?;

        if self.at_statement_end() {
            self.emit_arg(Op::FileFinish, 1);

            return Ok(());
        }

        loop {
            if !csv && matches!(self.peek(), Token::Tab | Token::Spc) {
                let token = self.advance();

                self.expect(Token::LParen)?;

                self.expression(1)?;

                self.expect(Token::RParen)?;

                let mode = if token == Token::Tab { 4 } else { 5 };

                self.emit_arg(Op::FileWrite, mode);
            } else {
                self.expression(1)?;

                let mode = if csv { 2 } else { 0 };

                self.emit_arg(Op::FileWrite, mode);
            }

            match self.peek() {
                Token::Comma => {
                    self.advance();

                    let mode = if csv { 3 } else { 1 };

                    self.emit_arg(Op::FileWrite, mode);

                    if self.at_statement_end() {
                        if csv {
                            return Err("expected WRITE value".into());
                        }

                        self.emit_arg(Op::FileFinish, 0);

                        break;
                    }
                }

                Token::Semicolon if !csv => {
                    self.advance();

                    if self.at_statement_end() {
                        self.emit_arg(Op::FileFinish, 0);

                        break;
                    }
                }

                _ if self.at_statement_end() => {
                    self.emit_arg(Op::FileFinish, 1);

                    break;
                }

                _ => {
                    return Err("expected file PRINT separator".into());
                }
            }
        }

        Ok(())
    }

    fn file_input_statement(&mut self, whole_line: bool) -> Result<(), String> {
        self.expect(Token::Hash)?;

        // 파일 번호
        self.expression(1)?;

        self.expect(Token::Comma)?;

        loop {
            let name = match self.advance() {
                Token::Ident(name) => name,

                other => {
                    return Err(format!("expected variable, got {other:?}"));
                }
            };

            let kind = self.variable_type(&name);
            let is_string = kind == BasicType::Text;
            let is_boolean = kind == BasicType::Boolean;

            if whole_line && !is_string {
                return Err("LINE INPUT requires string variable".into());
            }

            let (store, slot) = self.lvalue(name)?;

            let mut flags = 0u32;

            if is_string {
                flags |= 1;
            }

            if store == Op::SetArray {
                flags |= 2;
            }

            if whole_line {
                flags |= 4;
            }

            self.emit_arg(Op::FileRead, flags);

            if is_boolean {
                self.emit(Op::ParseBoolean);
            }

            // 기존 변수/배열 저장 Opcode 재사용
            self.emit_arg(store, slot);

            if whole_line || self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        if !self.at_statement_end() {
            return Err("expected end of file INPUT".into());
        }

        // 스택에 유지했던 파일 번호 제거
        self.emit_arg(Op::FileFinish, 0);

        Ok(())
    }

    fn statement_body(&mut self) -> Result<(), String> {
        let token = self.advance();
        use Token::*;

        if self.modern.is_some() {
            match &token {
                Goto | Gosub | On | Resume => {
                    return Err("Use structured control flow or CALL".into());
                }
                | If
                | Else
                | For
                | Next
                | While
                | Wend
                | Block
                | Sub
                | Function
                | End
                | Type
                | Struct
                | Module
                | Import => {
                    return Err("Structural statements must start on their own line".into());
                }
                Def if self.peek() != &Seg => {
                    return Err("Use FUNCTION instead of DEF FN".into());
                }
                DefInt | DefSng | DefDbl | DefStr => {
                    return Err("Use DIM ... AS instead".into());
                }
                Restore if !self.at_statement_end() => {
                    return Err("RESTORE cannot have a numbered target".into());
                }
                _ => {}
            }
        }

        match token {
            Eof => {
                return Ok(());
            }
            Let =>
                match self.advance() {
                    Ident(name) => self.assignment(name)?,
                    other => {
                        return Err(format!("expected variable after LET, got {other:?}"));
                    }
                }
            Ident(name) => self.assignment(name)?,
            Print => self.print_statement()?,
            Goto => {
                let target = self.target()?;
                self.jump_to_line(target);
            }
            If => self.if_statement()?,
            For => self.for_statement()?,
            Next => self.next_statement()?,
            While => self.while_statement()?,
            Wend => self.wend_statement()?,
            Locate => self.locate_statement()?,
            List => self.list_statement()?,
            Color => self.color_statement()?,
            Swap => self.swap_statement()?,
            Data => self.data_statement()?,
            Read => self.read_statement()?,
            Dim => self.dim_statement()?,
            On => self.on_statement()?,
            Resume => self.resume_statement()?,
            Restore => self.restore_statement()?,
            Key => self.key_statement()?,
            Option => self.option_statement()?,
            Def => {
                if self.peek() == &Token::Seg {
                    self.advance();
                    self.def_seg_statement()?;
                } else {
                    self.def_fn_statement()?;
                }
            }
            Window => self.window_statement()?,
            View => self.view_statement()?,
            DefInt => {
                self.def_type_statement(BasicType::Integer)?;
            }
            DefSng => {
                self.def_type_statement(BasicType::Single)?;
            }
            DefDbl => {
                self.def_type_statement(BasicType::Double)?;
            }
            DefStr => {
                self.def_type_statement(BasicType::Text)?;
            }
            Poke => self.poke_statement()?,
            Input => {
                let mut show_question = true;

                if self.peek() == &Token::Hash {
                    return self.file_input_statement(false);
                }

                // 안내 문자열이 있는 경우
                if let StringLit(prompt) = self.peek().clone() {
                    self.advance();

                    show_question = match self.advance() {
                        Semicolon => true,
                        Comma => false,

                        _ => {
                            return Err("expected ',' or ';' after prompt".into());
                        }
                    };

                    // 안내문 출력
                    let index = self.chunk.string_constant(prompt)?;

                    self.emit_arg(Op::StringConstant, index);
                    self.emit(Op::PrintSemi);
                }

                // 입력받을 변수
                let name = match self.advance() {
                    Ident(name) => name,

                    _ => {
                        return Err("expected variable after INPUT".into());
                    }
                };

                let kind = self.variable_type(&name);
                let is_boolean = kind == BasicType::Boolean;
                let is_string = kind == BasicType::Text || is_boolean;

                let (store, slot) = self.lvalue(name)?;

                let op = match (is_string, show_question) {
                    (false, true) => Op::Input,
                    (true, true) => Op::InputString,
                    (false, false) => Op::InputRaw,
                    (true, false) => Op::InputStringRaw,
                };

                self.emit(op);

                if is_boolean {
                    self.emit(Op::ParseBoolean);
                }

                self.emit_arg(store, slot);
            }
            Gosub => {
                let target = self.target()?;

                self.emit_line_target(Op::Gosub, target);
            }
            Return => {
                if self.modern.is_some() {
                    self.modern_return()?;
                } else {
                    self.emit(Op::Return);
                }
            }
            Randomize => {
                self.randomize_statement()?;
            }
            Error => {
                self.expression(1)?;

                self.emit(Op::RaiseError);
            }
            Width => {
                self.expression(1)?;

                self.emit(Op::Width);
            }
            Palette => self.palette_statement()?,
            Draw => {
                self.expression(1)?;
                self.emit(Op::Draw);
            }
            Screen => self.screen_statement()?,
            Pset => self.pixel_statement(Op::Pset)?,
            Preset => self.pixel_statement(Op::Preset)?,
            Line => {
                if self.peek() == &Token::Input {
                    self.advance();
                    self.file_input_statement(true)?;
                } else {
                    self.line_statement()?;
                }
            }
            Open => self.open_statement()?,
            Close => self.close_statement()?,
            Write => self.file_print_statement(true)?,
            Kill => {
                self.expression(1)?;

                self.emit(Op::KillFile);
            }
            Name => {
                self.expression(1)?;

                self.expect(Token::As)?;

                self.expression(1)?;

                self.emit(Op::RenameFile);
            }
            Files => {
                if self.at_statement_end() {
                    let index = self.chunk.string_constant("*".to_string())?;

                    self.emit_arg(Op::StringConstant, index);
                } else {
                    self.expression(1)?;
                }

                self.emit(Op::FilesList);
            }
            Circle => self.circle_statement()?,
            Paint => self.paint_statement()?,
            Pcopy => self.pcopy_statement()?,
            Get => self.get_sprite_statement()?,
            Put => self.put_sprite_statement()?,
            Stop => self.emit(Op::Stop),
            Cls => self.emit(Op::Cls),
            Tron => self.emit(Op::Tron),
            Troff => self.emit(Op::Troff),
            End => self.emit(Op::Halt),
            Beep => self.emit(Op::Beep),
            System => self.emit(Op::System),
            Play => self.play_statement()?,
            Sound => self.sound_statement()?,
            Call if self.modern.is_some() => {
                self.modern_call_statement()?;
            }
            Const if self.modern.is_some() => {
                self.modern_const()?;
            }
            other => {
                return Err(format!("expected statement, got {other:?}"));
            }
        }
        if !self.at_statement_end() {
            return Err(format!("expected statement separator, got {:?}", self.peek()));
        }

        Ok(())
    }

    fn statement(&mut self) -> Result<(), String> {
        let start = self.chunk.code.len();

        self.statement_body()?;

        let end = self.chunk.code.len();

        // DATA처럼 바이트코드가 없는 문장은 제외
        if end > start {
            self.chunk.statements.push(StatementSpan {
                start,
                end,
            });
        }

        Ok(())
    }

    // Pratt / precedence climbing: prefix first, then infix while binding
    // power permits. Every expression leaves exactly one value on the stack.
    fn expression(&mut self, min_prec: u8) -> Result<(), String> {
        use Token::*;
        match self.advance() {
            Number(n) => {
                let index = self.chunk.constant(n)?;
                self.emit_arg(Op::Constant, index);
            }
            Ident(name) => {
                let name = self.modern_qualified_name(name)?;

                if self.modern.is_some() && self.peek() == &Token::Dot {
                    self.modern_read_member(&name)?;
                } else if self.modern.is_some() && self.modern_has_procedure(&name) {
                    self.modern_call(&name, false)?;
                } else if name.starts_with("FN") && self.modern.is_none() {
                    self.user_function_call(&name)?;
                } else if name.starts_with("FN") {
                    self.user_function_call(&name)?;
                } else if let Some(slot) = self.local_slot(&name) {
                    if self.peek() == &Token::LParen {
                        return Err("function parameter cannot be indexed".into());
                    }

                    self.emit_arg(Op::GetLocal, slot);
                } else if let Some(id) = crate::string_functions::lookup(&name) {
                    self.string_function(id)?;
                } else if let Some(id) = crate::builtins::lookup(&name) {
                    self.builtin_function(id)?;
                } else if self.peek() == &Token::LParen {
                    let slot = self.array_slot(name)?;

                    self.array_args()?;

                    self.emit_arg(Op::GetArray, slot);
                } else {
                    let slot = self.global(name)?;

                    self.emit_arg(Op::GetGlobal, slot);
                }
            }
            StringLit(value) => {
                let index = self.chunk.string_constant(value)?;
                self.emit_arg(Op::StringConstant, index);
            }
            InkeyString => {
                self.emit(Op::InkeyString);
            }
            InputDollar => {
                self.expect(LParen)?;
                self.expression(1)?;
                self.expect(RParen)?;
                self.emit(Op::InputDollar);
            }
            Minus => {
                self.expression(12)?;
                self.emit(Op::Neg);
            }
            Plus => {
                self.expression(12)?;
            }
            Not => {
                self.expression(6)?;
                self.emit(Op::Not);
            }
            LParen => {
                self.expression(1)?;
                self.expect(RParen)?;
            }
            Point => {
                self.expect(Token::LParen)?;
                self.expression(1)?;

                if self.peek() == &Token::Comma {
                    self.advance();
                    self.expression(1)?;
                    self.expect(Token::RParen)?;
                    self.emit_arg(Op::MapCoord, 0);
                    self.emit(Op::Point);
                } else {
                    self.expect(Token::RParen)?;
                    self.emit(Op::PointCoord);
                }
            }
            Screen => {
                self.raw_xy()?;
                self.emit(Op::ScreenChar);
            }
            True => {
                self.emit_arg(Op::BoolConstant, 1);
            }
            False => {
                self.emit_arg(Op::BoolConstant, 0);
            }
            other => {
                return Err(format!("expected expression, got {other:?}"));
            }
        }
        while let Some((prec, op)) = infix(self.peek()) {
            if prec < min_prec {
                break;
            }
            self.advance();
            // +1 makes operators at the same precedence left-associative.
            self.expression(prec + 1)?;
            self.emit(op);
        }
        Ok(())
    }

    fn writable_global(&mut self, name: String) -> Result<u32, String> {
        if self.modern_binding(&name).is_some_and(|b| b.read_only) {
            return Err(format!("Cannot assign to CONST {name}"));
        }

        self.global(name)
    }
}

fn infix(token: &Token) -> Option<(u8, Op)> {
    use Token::*;

    Some(match token {
        // 논리 연산
        Imp => (1, Op::Imp),
        Eqv => (2, Op::Eqv),
        Xor => (3, Op::Xor),
        Or => (4, Op::Or),
        And => (5, Op::And),

        // 비교 연산
        Eq => (7, Op::Eq),
        Ne => (7, Op::Ne),
        Lt => (7, Op::Lt),
        Le => (7, Op::Le),
        Gt => (7, Op::Gt),
        Ge => (7, Op::Ge),

        // 산술 연산
        Plus => (8, Op::Add),
        Minus => (8, Op::Sub),

        Mod => (9, Op::Mod),

        Backslash => (10, Op::IntDiv),

        Star => (11, Op::Mul),
        Slash => (11, Op::Div),

        Caret => (13, Op::Pow),

        _ => {
            return None;
        }
    })
}
