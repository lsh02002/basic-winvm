use super::{ Compiler, Op, Token, Chunk, BasicType, UserFunction, StatementSpan };

use crate::scanner::scan;
use std::collections::{ HashMap, HashSet };
use crate::chunk::{ RecordType, RecordField };

// 컴파일러 내부에서 지역 변수 슬롯을 구분하는 플래그
pub(super) const LOCAL_SLOT: u32 = 0x8000_0000;

#[derive(Clone, Copy)]
pub(super) struct Binding {
    slot: u32,
    pub(super) kind: BasicType,
    array: bool,
    pub(super) read_only: bool,
}

#[derive(Clone, Copy)]
struct Signature {
    slot: usize,
    returns_value: bool,
}

#[derive(Clone, Copy)]
enum ScopeBlock {
    Plain,

    If {
        false_patch: usize,
        end_patch: Option<usize>,
    },

    For,
    While,
}

struct Procedure {
    definition: usize,
    skip: usize,
    returns_value: bool,
    result_type: BasicType,
}

struct PendingRecord {
    name: String,
    is_struct: bool,
    fields: Vec<RecordField>,
}

pub(super) struct Modern {
    scopes: Vec<HashMap<String, Binding>>,

    modules: HashSet<String>,
    module_globals: HashMap<String, HashMap<String, Binding>>,
    current_module: Option<String>,

    blocks: Vec<ScopeBlock>,

    procedures: HashMap<String, Signature>,

    calls: Vec<(usize, u32, u32)>,

    active: Option<Procedure>,

    record: Option<PendingRecord>,
}

impl Modern {
    fn new() -> Self {
        Self {
            // 최초 스코프는 모듈 스코프
            scopes: vec![HashMap::new()],

            modules: HashSet::new(),
            module_globals: HashMap::new(),
            current_module: None,

            blocks: Vec::new(),
            procedures: HashMap::new(),
            calls: Vec::new(),
            active: None,
            record: None,
        }
    }
}

fn qualified(module: Option<&str>, name: &str) -> String {
    if name.contains('.') {
        return name.to_string();
    }

    match module {
        Some(module) => format!("{module}.{name}"),
        None => name.to_string(),
    }
}

fn key(name: &str) -> String {
    if BasicType::from_name(name).is_some() {
        name[..name.len() - 1].to_string()
    } else {
        name.to_string()
    }
}

fn check_name(name: &str) -> Result<(), String> {
    if
        name.starts_with("FN") ||
        crate::builtins::lookup(name).is_some() ||
        crate::string_functions::lookup(name).is_some() ||
        crate::builtins::lookup(&key(name)).is_some() ||
        crate::string_functions::FUNCTIONS.iter().any(|f| key(f.0) == key(name))
    {
        return Err(format!("Reserved name {name}"));
    }

    Ok(())
}

pub fn compile(source: &str) -> Result<Chunk, String> {
    let mut c = Compiler {
        modern: Some(Modern::new()),
        ..Compiler::default()
    };

    c.chunk.modern = true;

    let mut lines = Vec::new();
    let mut module: Option<String> = None;

    // 1차 처리: 토큰 분석과 프로시저 사전 등록
    for (index, raw) in source.lines().enumerate() {
        let line = u32::try_from(index + 1).map_err(|_| "Too many source lines")?;

        let tokens = scan(raw.trim_start_matches('\u{feff}').trim()).map_err(|e|
            format!("line {line}: {e}")
        )?;

        // 줄 번호 문법 금지
        if matches!(tokens.first(), Some(Token::Number(_))) {
            return Err(format!("line {line}: remove the BASIC line number"));
        }

        match tokens.as_slice() {
            [Token::Module, Token::Ident(name), Token::Eof] => {
                if module.is_some() || BasicType::from_name(name).is_some() {
                    return Err(format!("line {line}: invalid or nested MODULE"));
                }

                check_name(name).map_err(|e| format!("line {line}: {e}"))?;

                if !c.modern.as_mut().unwrap().modules.insert(name.clone()) {
                    return Err(format!("line {line}: duplicate module {name}"));
                }

                module = Some(name.clone());
            }
            [Token::Module, ..] => {
                return Err(format!("line {line}: expected MODULE name"));
            }
            [Token::End, Token::Module, Token::Eof] => {
                if module.take().is_none() {
                    return Err(format!("line {line}: END MODULE without MODULE"));
                }
            }
            [Token::Import, ..] => {
                return Err(
                    format!(
                        "line {line}: use compile_file for IMPORT \
             at the start of a file"
                    )
                );
            }
            _ => {}
        }

        // SUB와 FUNCTION 사전 등록
        if matches!(tokens.first(), Some(Token::Sub | Token::Function)) {
            let returns_value = tokens[0] == Token::Function;

            let Some(Token::Ident(name)) = tokens.get(1) else {
                return Err(format!("line {line}: expected procedure name"));
            };

            if BasicType::from_name(name).is_some() {
                return Err("Use AS for a return type".into());
            }

            check_name(name)?;

            let name = qualified(module.as_deref(), name);
            let slot = c.chunk.function_names.len();

            if slot > 0x00ff_ffff {
                return Err("Too many procedures".into());
            }

            let previous = c.modern.as_mut().unwrap().procedures.insert(name.clone(), Signature {
                slot,
                returns_value,
            });

            if previous.is_some() {
                return Err(format!("Duplicate procedure {name}"));
            }

            c.chunk.function_names.push(name.clone());
        }

        // 물리적 줄 번호는 디버깅 용도로만 저장
        c.chunk.source_lines.push((line, raw.to_string()));

        lines.push((line, tokens));
    }

    if module.is_some() {
        return Err("unclosed MODULE".into());
    }

    // 2차 처리: 작성된 순서대로 바이트코드 생성
    for (line, tokens) in lines {
        c.line = line;
        c.tokens = tokens;
        c.pos = 0;

        c.modern_line().map_err(|e| format!("line {line}: {e}"))?;
    }

    let m = c.modern.as_ref().unwrap();

    if m.record.is_some() {
        return Err("Unclosed TYPE or STRUCT declaration".into());
    }

    if !m.blocks.is_empty() {
        return Err("Unclosed block".into());
    }

    if m.active.is_some() {
        return Err("Unclosed procedure".into());
    }

    // 함수 호출 시 인자 개수 검사
    for &(slot, argc, line) in &m.calls {
        let function = c.chunk.functions
            .iter()
            .find(|f| f.slot == slot)
            .ok_or("Undefined procedure")?;

        if function.params.len() != (argc as usize) {
            return Err(
                format!("line {line}: expected {} arguments, got {argc}", function.params.len())
            );
        }
    }

    c.emit(Op::Halt);

    c.chunk.statements.sort_by_key(|s| s.start);

    Ok(c.chunk)
}

impl Compiler {
    pub(super) fn modern_binding(&self, name: &str) -> Option<Binding> {
        let m = self.modern.as_ref()?;
        let name = key(name);

        if let Some((module, member)) = name.split_once('.') {
            if m.current_module.as_deref() == Some(module) {
                return m.scopes.first()?.get(member).copied();
            }

            return m.module_globals.get(module)?.get(member).copied();
        }

        m.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(&name).copied())
    }

    fn modern_symbol(&self, name: &str) -> String {
        qualified(self.modern.as_ref().unwrap().current_module.as_deref(), name)
    }

    pub(super) fn modern_qualified_name(&mut self, name: String) -> Result<String, String> {
        let is_module = self.modern.as_ref().is_some_and(|m| m.modules.contains(&name));

        if is_module && self.peek() == &Token::Dot {
            self.advance();

            let member = self.record_identifier()?;

            Ok(format!("{name}.{member}"))
        } else {
            Ok(name)
        }
    }

    fn begin_module(&mut self) -> Result<(), String> {
        let Token::Ident(name) = self.advance() else {
            return Err("expected MODULE name".into());
        };

        self.expect(Token::Eof)?;

        let m = self.modern.as_mut().unwrap();

        if m.current_module.is_some() || m.active.is_some() || !m.blocks.is_empty() {
            return Err("MODULE must start outside procedures and blocks".into());
        }

        let main = std::mem::take(&mut m.scopes[0]);

        m.module_globals.insert(String::new(), main);
        m.current_module = Some(name);

        Ok(())
    }

    fn end_module(&mut self) -> Result<(), String> {
        self.expect(Token::Eof)?;

        let m = self.modern.as_mut().unwrap();

        if m.active.is_some() || !m.blocks.is_empty() || m.record.is_some() {
            return Err("close procedures, blocks and records before END MODULE".into());
        }

        let name = m.current_module.take().ok_or("END MODULE without MODULE")?;
        let scope = std::mem::take(&mut m.scopes[0]);

        m.module_globals.insert(name, scope);
        m.scopes[0] = m.module_globals.remove("").unwrap_or_default();

        Ok(())
    }

    fn checked_binding(&self, name: &str) -> Result<Binding, String> {
        let binding = self
            .modern_binding(name)
            .ok_or_else(|| { format!("Undefined variable {name}") })?;

        if BasicType::from_name(name).is_some_and(|kind| kind != binding.kind) {
            return Err(format!("Type suffix mismatch: {name}"));
        }

        Ok(binding)
    }

    fn allocate_scalar(&mut self, name: &str, kind: BasicType) -> Result<u32, String> {
        if let Some(active) = &self.modern.as_ref().unwrap().active {
            // 함수 또는 서브루틴의 지역 변수
            let locals = &mut self.chunk.functions[active.definition].local_types;

            let slot = u32::try_from(locals.len()).map_err(|_| "Too many locals")?;

            if slot >= LOCAL_SLOT {
                return Err("Too many locals".into());
            }

            locals.push(kind);

            Ok(LOCAL_SLOT | slot)
        } else {
            // 모듈 수준 변수
            let slot = u32
                ::try_from(self.chunk.globals.len())
                .map_err(|_| "Too many module slots")?;

            if slot >= LOCAL_SLOT {
                return Err("Too many module slots".into());
            }

            self.chunk.globals.push(format!("@{slot}:{}{}", key(name), kind.suffix()));

            self.chunk.global_types.push(kind);

            Ok(slot)
        }
    }

    pub(super) fn modern_scalar_slot(&mut self, name: &str) -> Result<u32, String> {
        // FOR 루프 등에서 생성하는 내부 임시 변수
        if name.starts_with('@') {
            return self.allocate_scalar(name, BasicType::stored(name));
        }

        let binding = self.checked_binding(name)?;

        if binding.array {
            return Err(format!("{name} is an array"));
        }

        Ok(binding.slot)
    }

    pub(super) fn modern_array_slot(&self, name: &str) -> Result<u32, String> {
        let binding = self.checked_binding(name)?;

        if !binding.array {
            return Err(format!("{name} is not an array"));
        }

        Ok(binding.slot)
    }

    fn check_declaration(&self, name: &str) -> Result<(), String> {
        check_name(name)?;

        let m = self.modern.as_ref().unwrap();

        if m.modules.contains(&key(name)) {
            return Err(format!("name {name} is already a module"));
        }

        if m.procedures.contains_key(&self.modern_symbol(&key(name))) {
            return Err(format!("name {name} is already a procedure"));
        }

        if m.scopes.last().unwrap().contains_key(&key(name)) {
            return Err(format!("Duplicate declaration of {name}"));
        }

        Ok(())
    }

    fn insert_binding(&mut self, name: &str, binding: Binding) {
        self.modern.as_mut().unwrap().scopes.last_mut().unwrap().insert(key(name), binding);
    }

    fn parse_type(&mut self, name: &str) -> Result<BasicType, String> {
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
            // 사용자 정의 자료형 검색
            _ => {
                let t = self.modern_symbol(&t);

                let id = self.chunk.records
                    .iter()
                    .position(|record| record.name == t)
                    .ok_or_else(|| { format!("Unknown type {t}; declare TYPE first") })?;

                BasicType::Record(u32::try_from(id).map_err(|_| "Too many record types")?)
            }
        };

        if suffix.is_some_and(|t| t != kind) {
            return Err("Type suffix and AS type disagree".into());
        }

        Ok(kind)
    }

    fn emit_default(&mut self, kind: BasicType) -> Result<(), String> {
        if let BasicType::Record(type_id) = kind {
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

    pub(super) fn modern_dim(&mut self) -> Result<(), String> {
        self.modern_declaration(false)
    }

    pub(super) fn modern_const(&mut self) -> Result<(), String> {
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

                if matches!(kind, BasicType::Record(_)) {
                    return Err("Arrays of records are not supported yet".into());
                }

                let slot = u32::try_from(self.chunk.arrays.len()).map_err(|_| "Too many arrays")?;

                self.chunk.arrays.push(format!("{}{}", key(&name), kind.suffix()));

                self.insert_binding(&name, Binding {
                    slot,
                    kind,
                    array: true,
                    read_only: false,
                });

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

                self.insert_binding(&name, Binding {
                    slot,
                    kind,
                    array: false,
                    read_only,
                });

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

impl Compiler {
    fn push_block(&mut self, block: ScopeBlock) {
        let m = self.modern.as_mut().unwrap();

        m.blocks.push(block);

        // 새로운 Lexical Scope 진입
        m.scopes.push(HashMap::new());
    }

    fn pop_block(&mut self) -> Result<ScopeBlock, String> {
        let m = self.modern.as_mut().unwrap();

        let block = m.blocks.pop().ok_or("Unexpected block terminator")?;

        // 현재 스코프 제거
        m.scopes.pop();

        Ok(block)
    }

    fn modern_line(&mut self) -> Result<(), String> {
        if self.modern.as_ref().unwrap().record.is_some() {
            return self.modern_record_line();
        }

        let start = self.chunk.code.len();

        use Token::*;

        match self.peek().clone() {
            Module => {
                self.advance();
                self.begin_module()?;
            }

            Type | Struct => {
                let is_struct = self.advance() == Struct;
                self.begin_record(is_struct)?;
            }
            If => {
                self.advance();
                self.expression(1)?;
                self.expect(Then)?;
                self.expect(Eof)?;

                let false_patch = self.emit_arg(Op::JumpIfFalse, 0);

                self.push_block(ScopeBlock::If {
                    false_patch,
                    end_patch: None,
                });
            }

            Else => {
                self.advance();
                self.expect(Eof)?;

                let ScopeBlock::If { false_patch, end_patch: None } = self.pop_block()? else {
                    return Err("ELSE without matching IF".into());
                };

                let end_patch = self.emit_arg(Op::Jump, 0);

                let address = self.address()?;

                self.chunk.patch(false_patch, address);

                self.push_block(ScopeBlock::If {
                    false_patch,
                    end_patch: Some(end_patch),
                });
            }

            For => {
                self.advance();

                self.for_statement()?;
                self.expect(Eof)?;

                self.push_block(ScopeBlock::For);
            }

            Next => {
                self.advance();

                if !matches!(self.pop_block()?, ScopeBlock::For) {
                    return Err("NEXT without matching FOR".into());
                }

                let name = match self.peek().clone() {
                    Ident(name) => {
                        self.advance();
                        Some(name)
                    }
                    Eof => None,
                    _ => {
                        return Err("expected NEXT or NEXT variable".into());
                    }
                };

                self.expect(Eof)?;
                self.close_for(name)?;
            }

            While => {
                self.advance();

                self.while_statement()?;
                self.expect(Eof)?;

                self.push_block(ScopeBlock::While);
            }

            Wend => {
                self.advance();
                self.expect(Eof)?;

                if !matches!(self.pop_block()?, ScopeBlock::While) {
                    return Err("WEND without matching WHILE".into());
                }

                self.wend_statement()?;
            }

            Block => {
                self.advance();
                self.expect(Eof)?;

                self.push_block(ScopeBlock::Plain);
            }

            Sub | Function => {
                let returns_value = self.advance() == Function;

                self.begin_procedure(returns_value)?;
            }

            End => {
                self.advance();

                match self.advance() {
                    If => {
                        self.expect(Eof)?;

                        let ScopeBlock::If { false_patch, end_patch } = self.pop_block()? else {
                            return Err("END IF without IF".into());
                        };

                        let address = self.address()?;

                        self.chunk.patch(end_patch.unwrap_or(false_patch), address);
                    }

                    Block => {
                        self.expect(Eof)?;

                        if !matches!(self.pop_block()?, ScopeBlock::Plain) {
                            return Err("END BLOCK without BLOCK".into());
                        }
                    }

                    Module => self.end_module()?,

                    Sub => {
                        self.end_procedure(false)?;
                    }

                    Function => {
                        self.end_procedure(true)?;
                    }

                    Eof => {
                        if self.modern.as_ref().unwrap().current_module.is_some() {
                            return Err("bare END is not allowed inside MODULE".into());
                        }
                        self.emit(Op::Halt);
                    }

                    other => {
                        return Err(format!("Unexpected token after END: {other:?}"));
                    }
                }
            }

            // 기존 BASIC 명령어 처리기 재활용
            _ => {
                return self.compile_line();
            }
        }

        let end = self.chunk.code.len();

        if start < end {
            self.chunk.statements.push(StatementSpan {
                start,
                end,
            });
        }

        Ok(())
    }
}

impl Compiler {
    fn begin_procedure(&mut self, returns_value: bool) -> Result<(), String> {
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

        let symbol = self.modern_symbol(&name);
        let signature = *self.modern
            .as_ref()
            .unwrap()
            .procedures.get(&symbol)
            .ok_or("missing procedure declaration")?;

        // 프로시저용 스코프 생성
        self.modern.as_mut().unwrap().scopes.push(HashMap::new());

        let mut params = Vec::new();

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

                self.insert_binding(&param, Binding {
                    slot,
                    kind,
                    array: false,
                    read_only: false,
                });

                if self.peek() != &Token::Comma {
                    break;
                }

                self.advance();
            }
        }

        self.expect(Token::RParen)?;

        let result_type = if returns_value { self.parse_type(&name)? } else { BasicType::Single };

        self.expect(Token::Eof)?;

        // 일반 실행 흐름에서 함수 본문 건너뛰기
        let skip = self.emit_arg(Op::Jump, 0);

        let definition = self.chunk.functions.len();

        let entry = self.address()? as usize;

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

    fn end_procedure(&mut self, returns_value: bool) -> Result<(), String> {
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

    pub(super) fn modern_has_procedure(&self, name: &str) -> bool {
        self.modern.as_ref().unwrap().procedures.contains_key(&self.modern_symbol(name))
    }

    pub(super) fn modern_call(&mut self, name: &str, statement: bool) -> Result<(), String> {
        let symbol = self.modern_symbol(name);
        let signature = *self.modern
            .as_ref()
            .unwrap()
            .procedures.get(&symbol)
            .ok_or_else(|| format!("undefined procedure {name}"))?;

        if signature.returns_value == statement {
            return Err(
                (
                    if statement {
                        "FUNCTION must be used in an expression"
                    } else {
                        "SUB must be invoked with CALL"
                    }
                ).into()
            );
        }

        self.expect(Token::LParen)?;

        let mut argc = 0u32;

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

        self.modern.as_mut().unwrap().calls.push((signature.slot, argc, self.line));

        self.emit_arg(Op::CallUser, ((signature.slot as u32) << 8) | argc);

        Ok(())
    }

    pub(super) fn modern_call_statement(&mut self) -> Result<(), String> {
        let Token::Ident(name) = self.advance() else {
            return Err("expected SUB name after CALL".into());
        };

        let name = self.modern_qualified_name(name)?;

        self.modern_call(&name, true)
    }

    pub(super) fn modern_return(&mut self) -> Result<(), String> {
        let returns_value = self.modern
            .as_ref()
            .unwrap()
            .active.as_ref()
            .ok_or("RETURN outside procedure")?.returns_value;

        if returns_value {
            self.expression(1)?;
        } else if !self.at_statement_end() {
            return Err("SUB cannot return a value".into());
        }

        self.emit(Op::ReturnFn);

        Ok(())
    }

    fn record_identifier(&mut self) -> Result<String, String> {
        match self.advance() {
            Token::Ident(name) => Ok(name),

            // 기존 BASIC 키워드도 필드 이름으로 허용
            Token::Name => Ok("NAME".into()),
            Token::Width => Ok("WIDTH".into()),
            Token::Color => Ok("COLOR".into()),
            Token::Point => Ok("POINT".into()),
            Token::Key => Ok("KEY".into()),
            Token::Line => Ok("LINE".into()),
            Token::Screen => Ok("SCREEN".into()),
            Token::Window => Ok("WINDOW".into()),
            Token::View => Ok("VIEW".into()),

            other => Err(format!("Expected type or field name, got {other:?}")),
        }
    }

    fn begin_record(&mut self, is_struct: bool) -> Result<(), String> {
        let m = self.modern.as_ref().unwrap();

        if m.active.is_some() || !m.blocks.is_empty() {
            return Err("TYPE/STRUCT must be declared at module level".into());
        }

        let name = self.record_identifier()?;

        self.expect(Token::Eof)?;

        if
            BasicType::from_name(&name).is_some() ||
            matches!(name.as_str(), "INTEGER" | "SINGLE" | "DOUBLE" | "STRING" | "BOOLEAN")
        {
            return Err(format!("Invalid record type name {name}"));
        }

        check_name(&name)?;

        if self.modern.as_ref().unwrap().modules.contains(&name) {
            return Err("record name is already a module".into());
        }

        let name = self.modern_symbol(&name);

        if
            self.chunk.records.iter().any(|record| record.name == name) ||
            self.modern.as_ref().unwrap().procedures.contains_key(&name)
        {
            return Err(format!("Duplicate record type {name}"));
        }

        self.modern.as_mut().unwrap().record = Some(PendingRecord {
            name,
            is_struct,
            fields: Vec::new(),
        });

        Ok(())
    }

    fn modern_record_line(&mut self) -> Result<(), String> {
        if self.peek() == &Token::Eof {
            return Ok(());
        }

        // END TYPE 또는 END STRUCT 처리
        if self.peek() == &Token::End {
            self.advance();

            let is_struct = match self.advance() {
                Token::Type => false,
                Token::Struct => true,

                _ => {
                    return Err("Expected END TYPE or END STRUCT".into());
                }
            };

            self.expect(Token::Eof)?;

            let record = self.modern.as_mut().unwrap().record.take().unwrap();

            if record.is_struct != is_struct {
                return Err("Record declaration terminator mismatch".into());
            }

            if record.fields.is_empty() {
                return Err("Record type requires at least one field".into());
            }

            let mut cells = 1usize;
            let mut depth = 1usize;

            for field in &record.fields {
                if let BasicType::Record(id) = field.kind {
                    let nested = self.chunk.records
                        .get(id as usize)
                        .ok_or("Invalid nested record")?;

                    cells = cells.checked_add(nested.cells).ok_or("Record too large")?;

                    depth = depth.max(nested.depth + 1);
                } else {
                    cells = cells.checked_add(1).ok_or("Record too large")?;
                }

                if cells > 4096 || depth > 32 {
                    return Err("Record too large or deeply nested".into());
                }
            }

            self.chunk.records.push(RecordType {
                name: record.name,
                fields: record.fields,
                cells,
                depth,
            });

            return Ok(());
        }

        // DIM 필드 선언도 선택적으로 허용
        if self.peek() == &Token::Dim {
            self.advance();
        }

        let name = self.record_identifier()?;

        if BasicType::from_name(&name).is_some() || self.peek() != &Token::As {
            return Err("Record field requires NAME AS TYPE".into());
        }

        let kind = self.parse_type(&name)?;

        self.expect(Token::Eof)?;

        let record = self.modern.as_mut().unwrap().record.as_mut().unwrap();

        if record.fields.iter().any(|field| field.name == name) {
            return Err(format!("Duplicate record field {name}"));
        }

        if record.fields.len() >= 4095 {
            return Err("Too many record fields".into());
        }

        record.fields.push(RecordField {
            name,
            kind,
        });

        Ok(())
    }

    fn modern_member_path(&mut self, name: &str) -> Result<Vec<u32>, String> {
        let binding = self.checked_binding(name)?;

        if binding.array {
            return Err("Record arrays are not supported yet".into());
        }

        let mut kind = binding.kind;
        let mut path = Vec::new();

        while self.peek() == &Token::Dot {
            self.advance();

            let field_name = self.record_identifier()?;

            let BasicType::Record(type_id) = kind else {
                return Err(format!("Field {field_name} requires a record"));
            };

            let record = self.chunk.records.get(type_id as usize).ok_or("Invalid record type")?;

            let (index, field) = record.fields
                .iter()
                .enumerate()
                .find(|(_, field)| { field.name == field_name })
                .ok_or_else(|| { format!("Unknown field {field_name} in {}", record.name) })?;

            path.push(u32::try_from(index).map_err(|_| "Too many record fields")?);

            kind = field.kind;
        }

        if path.is_empty() {
            return Err("Expected field access".into());
        }

        Ok(path)
    }

    pub(super) fn modern_read_member(&mut self, name: &str) -> Result<(), String> {
        let path = self.modern_member_path(name)?;

        let slot = self.modern_scalar_slot(name)?;

        self.emit_arg(Op::GetGlobal, slot);

        for index in path {
            self.emit_arg(Op::GetField, index);
        }

        Ok(())
    }

    pub(super) fn modern_assign_member(&mut self, name: String) -> Result<(), String> {
        let path = self.modern_member_path(&name)?;

        // Const 구조체의 필드 변경 방지
        let slot = self.writable_global(name)?;

        self.expect(Token::Eq)?;
        self.expression(1)?;
        self.emit_arg(Op::GetGlobal, slot);

        let index = u32
            ::try_from(self.chunk.field_paths.len())
            .map_err(|_| "Too many field paths")?;

        self.chunk.field_paths.push(path);
        self.emit_arg(Op::SetFieldPath, index);
        self.emit_arg(Op::SetGlobal, slot);

        Ok(())
    }
}
