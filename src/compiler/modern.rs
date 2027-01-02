use super::{BasicType, Chunk, Compiler, Op, StatementSpan, Token, UserFunction};

use crate::chunk::{RecordField, RecordType};
use crate::scanner::scan;
use std::collections::{HashMap, HashSet};

mod class;
mod closure;
mod collection;
mod control_flow;
mod declaration;
mod event;
mod exception;
mod gui_event;
mod namespace;
mod procedure;
mod property;
mod record;
mod scope;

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum TryPhase {
    Body,
    Catch,
    Finally,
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

    Try {
        region: u32,
        phase: TryPhase,
    },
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

struct PendingClass {
    name: String,
    type_id: Option<u32>,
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
    class: Option<PendingClass>,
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
            class: None,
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
    if crate::compiler::database::is_reserved(name)
        || crate::compiler::multi_window::is_reserved(name)
        || matches!(
            name,
            "LIST"
                | "DICTIONARY"
                | "CLOSURE"
                | "LAMBDA"
                | "ASYNC"
                | "AWAIT"
                | "TASK"
                | "DELAY"
                | "GUIOPEN"
                | "GUIRUN"
                | "GUICLOSE"
                | "GUIPOLL"
                | "GUIISOPEN"
                | "GUIADDCONTROL"
                | "GUISETTEXT"
                | "GUIGETTEXT"
                | "GUISETCHECKED"
                | "GUIISCHECKED"
                | "GUIADDITEM"
                | "GUISELECTITEM"
                | "GUISELECTEDINDEX"
                | "GUIADDHANDLER"
                | "GUIREMOVEHANDLER"
                | "GUISETPROGRESS"
                | "GUIGETPROGRESS"
                | "GUIADDMENUITEM"
                | "GUISTARTTIMER"
                | "GUISTOPTIMER"
                | "GUIMESSAGEBOX"
                | "GUIOPENFILEDIALOG"
                | "GUISAVEFILEDIALOG"
                | "GUIGRIDADDCOLUMN"
                | "GUIGRIDADDROW"
                | "GUIGRIDSETCELL"
                | "GUIGRIDGETCELL"
                | "GUIGRIDSELECTEDROW"
                | "GUIGRIDROWCOUNT"
                | "GUIGRIDCLEAR"
                | "GUITREEADDNODE"
                | "GUITREESELECTEDNODE"
                | "GUITABADD"
                | "GUITABATTACH"
                | "GUITABSELECT"
                | "GUITABSELECTEDINDEX"
        )
        || name.starts_with("FN")
        || crate::builtins::lookup(name).is_some()
        || crate::string_functions::lookup(name).is_some()
        || crate::builtins::lookup(&key(name)).is_some()
        || crate::string_functions::FUNCTIONS
            .iter()
            .any(|f| key(f.0) == key(name))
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
    let mut class: Option<String> = None;
    let mut property_body: Option<bool> = None;

    // 1차 처리: 토큰 분석과 프로시저 사전 등록
    for (index, raw) in source.lines().enumerate() {
        let line = u32::try_from(index + 1).map_err(|_| "Too many source lines")?;

        let tokens = scan(raw.trim_start_matches('\u{feff}').trim())
            .map_err(|e| format!("line {line}: {e}"))?;

        let mut tokens = property::lower_property_line(tokens, &mut property_body, class.is_some())
            .map_err(|e| format!("line {line}: {e}"))?;

        let is_async = matches!(tokens.first(), Some(Token::Ident(name)) if name == "ASYNC");

        if is_async {
            if class.is_some() || tokens.get(1) != Some(&Token::Function) {
                return Err(format!(
                    "line {line}: ASYNC FUNCTION is supported only at module level"
                ));
            }

            tokens.remove(0);
        }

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
                return Err(format!(
                    "line {line}: use compile_file for IMPORT \
             at the start of a file"
                ));
            }
            [Token::Class, Token::Ident(name), Token::Eof] => {
                if class.is_some() {
                    return Err(format!("line {line}: Nested CLASS is not supported"));
                }

                check_name(name)?;

                class = Some(qualified(module.as_deref(), name));
            }
            [Token::Class, ..] => {
                return Err(format!("line {line}: expected CLASS name"));
            }

            [Token::End, Token::Class, Token::Eof] => {
                if class.take().is_none() {
                    return Err(format!("line {line}: END CLASS without CLASS"));
                }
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

            // 클래스 또는 모듈 이름을 포함한 프로시저 이름 생성
            let name = if let Some(class_name) = &class {
                format!("{class_name}.{name}")
            } else {
                qualified(module.as_deref(), name)
            };

            let slot = c.chunk.function_names.len();

            if slot > 0x00ff_ffff {
                return Err("Too many procedures".into());
            }

            let previous = c.modern.as_mut().unwrap().procedures.insert(
                name.clone(),
                Signature {
                    slot,
                    returns_value,
                },
            );

            if previous.is_some() {
                return Err(format!("Duplicate procedure {name}"));
            }

            // 클래스 메서드 등록
            if class.is_some() {
                c.chunk.method_slots.push(slot);
            }

            if is_async {
                c.chunk.async_slots.push(slot);
            }

            c.chunk.function_names.push(name.clone());
        }

        // 물리적 줄 번호는 디버깅 용도로만 저장
        c.chunk.source_lines.push((line, raw.to_string()));

        lines.push((line, tokens));
    }

    if property_body.is_some() {
        return Err("Unclosed PROPERTY".into());
    }

    if class.is_some() {
        return Err("Unclosed CLASS".into());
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

    if m.class.is_some() {
        return Err("Unclosed CLASS".into());
    }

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
        let function = c
            .chunk
            .functions
            .iter()
            .find(|f| f.slot == slot)
            .ok_or("Undefined procedure")?;

        if function.params.len() != (argc as usize) {
            let hidden = c.chunk.method_slots.contains(&slot) as usize;
            let expected = function.params.len().saturating_sub(hidden);
            let actual = (argc as usize).saturating_sub(hidden);

            return Err(format!(
                "line {line}: expected {expected} arguments, got {actual}"
            ));
        }
    }

    c.validate_class_properties()?;
    c.validate_event_bindings()?;

    c.emit(Op::Halt);

    c.chunk.statements.sort_by_key(|s| s.start);

    Ok(c.chunk)
}
