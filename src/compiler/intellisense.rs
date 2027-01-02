// Tolerant editor index. This is not the executing compiler's semantic state.
mod api;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};

#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: &'static str,
    pub detail: String,
    pub line: usize,
    ty: Option<String>,
}

impl Symbol {
    fn new(
        name: &str,
        kind: &'static str,
        detail: String,
        line: usize,
        ty: Option<String>,
    ) -> Self {
        Self {
            name: name.to_owned(),
            kind,
            detail,
            line,
            ty,
        }
    }
}

fn key(name: &str) -> String {
    name.trim_end_matches(['$', '%', '!', '#'])
        .to_ascii_uppercase()
}
fn eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
fn ident(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
}
fn qualified(module: &str, name: &str) -> String {
    if module.is_empty() || name.contains('.') {
        name.to_ascii_uppercase()
    } else {
        format!("{}.{}", module, name.to_ascii_uppercase())
    }
}
fn type_key(module: &str, name: &str) -> String {
    let word = name.to_ascii_uppercase();
    if matches!(
        word.as_str(),
        "INTEGER"
            | "DOUBLE"
            | "SINGLE"
            | "STRING"
            | "BOOLEAN"
            | "LIST"
            | "DICTIONARY"
            | "CLOSURE"
            | "TASK"
    ) {
        word
    } else {
        qualified(module, &word)
    }
}
fn normalize(source: &str) -> String {
    source.replace("\r\n", "\n").replace('\r', "\n")
}

// Tokenizes unfinished lines; strings and comments cannot introduce declarations.
fn words(line: &str) -> Vec<String> {
    let b = line.as_bytes();
    let mut result = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let ch = b[i];
        if ch == b'\'' {
            break;
        }
        if ch == b'"' {
            i += 1;
            while i < b.len() {
                let c = b[i];
                i += 1;
                if c == b'"' {
                    break;
                }
            }
            result.push("<string>".into());
        } else if ch.is_ascii_alphanumeric() || ch == b'_' {
            let start = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            if matches!(b.get(i), Some(b'$' | b'%' | b'!' | b'#')) {
                i += 1;
            }
            let word = &line[start..i];
            if eq(word, "REM") {
                break;
            }
            result.push(word.to_owned());
        } else {
            if ch.is_ascii() && !ch.is_ascii_whitespace() {
                result.push((ch as char).to_string());
            }
            i += 1;
        }
    }
    result
}

fn at(tokens: &[String], index: usize) -> &str {
    tokens.get(index).map(String::as_str).unwrap_or("")
}
fn declaration_type(tokens: &[String], module: &str) -> String {
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate().skip(1) {
        match t.as_str() {
            "(" => {
                depth += 1;
            }
            ")" => {
                depth = depth.saturating_sub(1);
            }
            "=" if depth == 0 => {
                break;
            }
            _ if depth == 0 && eq(t, "AS") => {
                let mut name = at(tokens, i + 1).to_owned();
                if at(tokens, i + 2) == "." && ident(at(tokens, i + 3)) {
                    name.push('.');
                    name.push_str(at(tokens, i + 3));
                }
                if ident(&name) {
                    return type_key(module, &name);
                }
                break;
            }
            _ => {}
        }
    }
    let name = at(tokens, 0);
    (match name.chars().last() {
        Some('$') => "STRING",
        Some('%') => "INTEGER",
        Some('#') => "DOUBLE",
        _ => "SINGLE",
    })
    .into()
}

fn segments(tokens: &[String]) -> Vec<&[String]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, t) in tokens.iter().enumerate() {
        match t.as_str() {
            "(" => {
                depth += 1;
            }
            ")" => {
                depth = depth.saturating_sub(1);
            }
            "," if depth == 0 => {
                parts.push(&tokens[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&tokens[start..]);
    parts
}

fn variable(tokens: &[String], module: &str, kind: &'static str, line: usize) -> Option<Symbol> {
    let name = at(tokens, 0);
    if !ident(name) {
        return None;
    }
    let ty = declaration_type(tokens, module);
    Some(Symbol::new(
        name,
        kind,
        format!("{name} As {ty}"),
        line,
        Some(ty),
    ))
}

#[derive(Default)]
struct Index {
    members: HashMap<String, Vec<Symbol>>,
    module: String,
    record: Option<String>,
    procedure: bool,
    scopes: Vec<(&'static str, Vec<Symbol>)>,
    outline: Vec<Symbol>,
}

impl Index {
    fn add(&mut self, owner: String, symbol: Symbol) {
        let items = self.members.entry(owner).or_default();
        if !items.iter().any(|s| key(&s.name) == key(&symbol.name)) {
            items.push(symbol.clone());
        }
        self.outline.push(symbol);
    }

    fn enter(&mut self, kind: &'static str) {
        self.scopes.push((kind, Vec::new()));
    }
    fn close(&mut self, kind: &str) {
        // Never pop through a procedure frame when a malformed block closes.
        if let Some(i) = self.scopes.iter().rposition(|(k, _)| *k == kind) {
            self.scopes.truncate(i);
        }
    }
    fn local(&mut self, s: Symbol) {
        if let Some((_, frame)) = self.scopes.last_mut() {
            frame.push(s);
        } else {
            self.add(self.module.clone(), s);
        }
    }

    fn consume(&mut self, line: &str, lineno: usize) {
        let t = words(line);
        let first = at(&t, 0).to_ascii_uppercase();
        let second = at(&t, 1).to_ascii_uppercase();

        if first == "END" {
            match second.as_str() {
                "MODULE" => {
                    self.module.clear();
                    self.record = None;
                    self.procedure = false;
                    self.scopes.clear();
                }
                "TYPE" | "STRUCT" | "CLASS" => {
                    self.record = None;
                    self.procedure = false;
                    self.scopes.clear();
                }
                "SUB" | "FUNCTION" | "PROPERTY" => {
                    self.procedure = false;
                    self.scopes.clear();
                }
                "IF" | "BLOCK" | "TRY" => self.close(&second),
                _ => {}
            }
            return;
        }
        if first == "MODULE" && ident(at(&t, 1)) {
            let name = at(&t, 1);
            self.module = name.to_ascii_uppercase();
            self.record = None;
            self.procedure = false;
            self.scopes.clear();
            self.add(
                String::new(),
                Symbol::new(
                    name,
                    "Module",
                    format!("Module {name}"),
                    lineno,
                    Some(self.module.clone()),
                ),
            );
            self.members.entry(self.module.clone()).or_default();
            return;
        }
        if matches!(first.as_str(), "TYPE" | "STRUCT" | "CLASS") && ident(at(&t, 1)) {
            let name = at(&t, 1);
            let id = qualified(&self.module, name);
            let kind = match first.as_str() {
                "CLASS" => "Class",
                "STRUCT" => "Struct",
                _ => "Type",
            };
            self.add(
                self.module.clone(),
                Symbol::new(
                    name,
                    kind,
                    format!("{kind} {name}"),
                    lineno,
                    Some(id.clone()),
                ),
            );
            self.members.entry(id.clone()).or_default();
            self.record = Some(id);
            self.procedure = false;
            self.scopes.clear();
            return;
        }

        let name_index = if matches!(first.as_str(), "SUB" | "FUNCTION") {
            Some(1)
        } else if (first == "ASYNC" && second == "FUNCTION")
            || (first == "PROPERTY" && matches!(second.as_str(), "GET" | "SET"))
        {
            Some(2)
        } else {
            None
        };
        if let Some(i) = name_index {
            let name = at(&t, i);
            if !ident(name) {
                return;
            }
            let owner = self.record.clone().unwrap_or_else(|| self.module.clone());
            let kind = if first == "PROPERTY" {
                "Property"
            } else if self.record.is_some() {
                "Method"
            } else if first == "SUB" {
                "Sub"
            } else {
                "Function"
            };
            let detail: String = line.trim().chars().take(240).collect();
            let result_type = if first == "FUNCTION"
                || first == "ASYNC"
                || (first == "PROPERTY" && second == "GET")
            {
                Some(declaration_type(&t[i..], &self.module))
            } else {
                None
            };
            self.add(owner, Symbol::new(name, kind, detail, lineno, result_type));
            self.procedure = true;
            self.scopes.clear();
            self.enter("PROCEDURE");
            if let Some(record) = self.record.clone() {
                self.local(Symbol::new(
                    "ME",
                    "Parameter",
                    format!("Me As {record}"),
                    lineno,
                    Some(record),
                ));
            }
            if let Some(start) = t.iter().position(|x| x == "(") {
                if let Some(end) = t.iter().rposition(|x| x == ")") {
                    if start < end {
                        for part in segments(&t[start + 1..end]) {
                            if let Some(p) = variable(part, &self.module, "Parameter", lineno) {
                                self.local(p);
                            }
                        }
                    }
                }
            }
            return;
        }
        if let Some(owner) = self.record.clone() {
            if !self.procedure {
                if first == "EVENT" && ident(at(&t, 1)) {
                    self.add(
                        owner,
                        Symbol::new(
                            at(&t, 1),
                            "Event",
                            line.trim().chars().take(240).collect(),
                            lineno,
                            None,
                        ),
                    );
                } else if ident(at(&t, 0)) && eq(at(&t, 1), "AS") {
                    if let Some(field) = variable(&t, &self.module, "Field", lineno) {
                        self.add(owner, field);
                    }
                }
                return;
            }
        }

        match first.as_str() {
            "DIM" | "CONST" => {
                let kind = if first == "CONST" {
                    "Constant"
                } else {
                    "Variable"
                };
                for part in segments(&t[1..]) {
                    if let Some(s) = variable(part, &self.module, kind, lineno) {
                        self.local(s);
                    }
                }
            }
            "IF" if t.last().is_some_and(|x| eq(x, "THEN")) => self.enter("IF"),
            "ELSE" => {
                self.close("IF");
                self.enter("IF");
            }
            "FOR" => self.enter("FOR"),
            "NEXT" => self.close("FOR"),
            "WHILE" => self.enter("WHILE"),
            "WEND" => self.close("WHILE"),
            "BLOCK" => self.enter("BLOCK"),
            "TRY" => self.enter("TRY"),
            "CATCH" => {
                self.close("TRY");
                self.enter("TRY");
                if let Some(s) = variable(&t[1..], &self.module, "Variable", lineno) {
                    self.local(s);
                }
            }
            "FINALLY" => {
                self.close("TRY");
                self.enter("TRY");
            }
            _ => {}
        }
    }

    fn parse(source: &str) -> Self {
        let mut index = Self::default();
        for (line, text) in normalize(source).lines().enumerate() {
            index.consume(text, line + 1);
        }
        index
    }

    fn merge_modules(&mut self, other: Index) {
        for module in other
            .members
            .get("")
            .into_iter()
            .flatten()
            .filter(|s| s.kind == "Module")
        {
            let id = module.name.to_ascii_uppercase();
            if self.members.contains_key(&id) {
                continue;
            }
            let root = self.members.entry(String::new()).or_default();
            if !root.iter().any(|s| eq(&s.name, &module.name)) {
                root.push(module.clone());
            }
            for (k, items) in &other.members {
                if k == &id || k.starts_with(&format!("{id}.")) {
                    self.members
                        .entry(k.clone())
                        .or_insert_with(|| items.clone());
                }
            }
        }
    }
}

const KEYWORDS: &str =
    "Dim Const As Integer Single Double String Boolean True False If Then Else End For To Step Next While Wend Sub Function Return Call Class Struct Type New Me Property Get Set Event RaiseEvent AddHandler RemoveHandler AddressOf Try Catch Finally Throw Import Module Block List Dictionary Lambda Closure Async Await Task And Or Not Xor Mod Print Input Open Close Read Write Stop Cls Locate Color Randomize Screen Pset Line Circle";

fn standard() -> Vec<Symbol> {
    let mut items = Vec::new();
    for word in KEYWORDS.split_whitespace() {
        items.push(Symbol::new(word, "Keyword", word.into(), 0, None));
    }
    for &(name, kind, detail) in api::API {
        items.push(Symbol::new(name, kind, detail.into(), 0, None));
    }
    for &(name, min, max) in crate::builtins::FUNCTIONS
        .iter()
        .chain(crate::string_functions::FUNCTIONS)
    {
        let detail = if min == max {
            format!("{name}({min} arguments)")
        } else {
            format!("{name}({min}..{max} arguments)")
        };
        items.push(Symbol::new(name, "Builtin", detail, 0, None));
    }
    items
}

fn collection_members(ty: &str) -> Vec<Symbol> {
    let specs: &[(&str, &str)] = match ty {
        "LIST" => &[
            ("Add", "Add(value)"),
            ("Insert", "Insert(index, value)"),
            ("Contains", "Contains(value) As Boolean"),
            ("Get", "Get(index)"),
            ("Set", "Set(index, value)"),
            ("Remove", "Remove(index)"),
            ("Count", "Count() As Integer"),
            ("Clear", "Clear()"),
        ],
        "DICTIONARY" => &[
            ("Add", "Add(key, value)"),
            ("ContainsKey", "ContainsKey(key) As Boolean"),
            ("Get", "Get(key)"),
            ("Set", "Set(key, value)"),
            ("Remove", "Remove(key)"),
            ("Count", "Count() As Integer"),
            ("Clear", "Clear()"),
        ],
        _ => &[],
    };
    specs
        .iter()
        .map(|(name, sig)| Symbol::new(name, "Method", (*sig).into(), 0, None))
        .collect()
}

fn visible(full: &Index, before: &Index) -> Vec<Symbol> {
    let mut result = BTreeMap::<String, Symbol>::new();
    let mut add = |s: &Symbol| {
        let lookup = if s.kind == "Builtin" {
            s.name.to_ascii_uppercase()
        } else {
            key(&s.name)
        };
        result.entry(lookup).or_insert_with(|| s.clone());
    };
    for (_, frame) in before.scopes.iter().rev() {
        for s in frame.iter().rev() {
            add(s);
        }
    }
    for s in before.members.get(&before.module).into_iter().flatten() {
        add(s);
    }
    for s in full.members.get(&before.module).into_iter().flatten() {
        if !matches!(s.kind, "Variable" | "Constant") {
            add(s);
        }
    }
    // Methods require ME. Module names are visible in the editor index.
    for s in full
        .members
        .get("")
        .into_iter()
        .flatten()
        .filter(|s| s.kind == "Module")
    {
        add(s);
    }
    for s in standard() {
        add(&s);
    }
    result.into_values().collect()
}

fn member_candidates(full: &Index, owner: &str) -> Vec<Symbol> {
    if matches!(owner, "LIST" | "DICTIONARY") {
        collection_members(owner)
    } else {
        full.members.get(owner).cloned().unwrap_or_default()
    }
}

fn resolve_member(full: &Index, visible: &[Symbol], receiver: &[String]) -> Vec<Symbol> {
    let Some(first) = receiver.first() else {
        return Vec::new();
    };
    let Some(mut owner) = visible
        .iter()
        .find(|s| key(&s.name) == key(first))
        .and_then(|s| s.ty.clone())
    else {
        return Vec::new();
    };
    for component in &receiver[1..] {
        let Some(next) = member_candidates(full, &owner)
            .into_iter()
            .find(|s| key(&s.name) == key(component))
            .and_then(|s| s.ty)
        else {
            return Vec::new();
        };
        owner = next;
    }
    member_candidates(full, &owner)
}

#[derive(Debug)]
pub struct Context {
    pub start: usize,
    pub end: usize,
    pub prefix: String,
    receiver: Vec<String>,
    line_start: usize,
    pub valid: bool,
}
fn word_unit(c: u16) -> bool {
    c <= 127 && ((c as u8).is_ascii_alphanumeric() || matches!(c, 95 | 36 | 37 | 33 | 35))
}
fn line_context(text: &[u16], caret: usize) -> Result<Context, String> {
    if caret > text.len() {
        return Err("Invalid cursor".into());
    }
    let line_start = text[..caret]
        .iter()
        .rposition(|c| matches!(*c, 10 | 13))
        .map_or(0, |n| n + 1);
    let mut start = caret;
    while start > line_start && word_unit(text[start - 1]) {
        start -= 1;
    }
    let mut end = caret;
    while end < text.len() && word_unit(text[end]) {
        end += 1;
    }
    let prefix = String::from_utf16_lossy(&text[start..caret]);
    let mut receiver = Vec::new();
    let mut i = start;
    while i > line_start {
        while i > line_start && matches!(text[i - 1], 32 | 9) {
            i -= 1;
        }
        if i == line_start || text[i - 1] != 46 {
            break;
        }
        i -= 1;
        while i > line_start && matches!(text[i - 1], 32 | 9) {
            i -= 1;
        }
        let last = i;
        while i > line_start && word_unit(text[i - 1]) {
            i -= 1;
        }
        if i == last {
            break;
        }
        receiver.push(String::from_utf16_lossy(&text[i..last]));
    }
    receiver.reverse();
    let mut quote = false;
    let mut comment = false;
    let mut pos = line_start;
    while pos < caret {
        let c = text[pos];
        if c == 34 {
            quote = !quote;
            pos += 1;
        } else if !quote && c == 39 {
            comment = true;
            break;
        } else if !quote && word_unit(c) {
            let a = pos;
            while pos < caret && word_unit(text[pos]) {
                pos += 1;
            }
            if eq(&String::from_utf16_lossy(&text[a..pos]), "REM") {
                comment = true;
                break;
            }
        } else {
            pos += 1;
        }
    }
    Ok(Context {
        start,
        end,
        prefix: prefix.clone(),
        receiver,
        line_start,
        valid: !quote && !comment && (prefix.is_empty() || ident(&prefix)),
    })
}

pub fn context(text: &[u16], caret: usize) -> Result<Context, String> {
    line_context(text, caret)
}

pub fn stamp(text: &[u16], caret: usize) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    caret.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn signature_hint(full: &Index, visible: &[Symbol], current: &str) -> String {
    let t = words(current);
    let mut stack: Vec<(Vec<String>, usize)> = Vec::new();
    for (i, tok) in t.iter().enumerate() {
        match tok.as_str() {
            "(" => {
                let mut name = Vec::new();
                let mut p = i;
                if p > 0 && ident(at(&t, p - 1)) {
                    name.push(t[p - 1].clone());
                    p -= 1;
                    while p >= 2 && t[p - 1] == "." && ident(at(&t, p - 2)) {
                        name.push(t[p - 2].clone());
                        p -= 2;
                    }
                    name.reverse();
                }
                stack.push((name, 1));
            }
            ")" => {
                stack.pop();
            }
            "," => {
                if let Some((_, n)) = stack.last_mut() {
                    *n += 1;
                }
            }
            _ => {}
        }
    }
    for (chain, arg) in stack.into_iter().rev() {
        let Some(name) = chain.last() else {
            continue;
        };
        let candidates = if chain.len() == 1 {
            visible.to_vec()
        } else {
            resolve_member(full, visible, &chain[..chain.len() - 1])
        };
        if let Some(s) = candidates.iter().find(|s| {
            eq(&s.name, name)
                && matches!(
                    s.kind,
                    "Function"
                        | "Sub"
                        | "Method"
                        | "Builtin"
                        | "GUI API"
                        | "Studio API"
                        | "Database"
                        | "Task API"
                )
        }) {
            return format!("{} | Arg {}", s.detail, arg);
        }
    }
    String::new()
}

pub struct Suggestions {
    pub items: Vec<Symbol>,
    pub hint: String,
    pub stamp: String,
}

pub fn suggest(
    text: &[u16],
    caret: usize,
    other_sources: &[String],
    show_all: bool,
) -> Result<Suggestions, String> {
    let ctx = context(text, caret)?;
    let stamp = stamp(text, caret);
    if !show_all && text.len() > 65_536 {
        return Ok(Suggestions {
            items: Vec::new(),
            hint: "Large file: use Suggest".into(),
            stamp,
        });
    }
    let source = String::from_utf16_lossy(text);
    let mut full = Index::parse(&source);
    for source in other_sources {
        full.merge_modules(Index::parse(source));
    }
    let before = Index::parse(&String::from_utf16_lossy(&text[..ctx.line_start]));
    let visible = visible(&full, &before);
    let current = String::from_utf16_lossy(&text[ctx.line_start..caret]);
    let hint = signature_hint(&full, &visible, &current);
    let mut items = if !ctx.valid || (!show_all && ctx.prefix.is_empty() && ctx.receiver.is_empty())
    {
        Vec::new()
    } else if ctx.receiver.is_empty() {
        visible
    } else {
        resolve_member(&full, &visible, &ctx.receiver)
    };
    let prefix = ctx.prefix.to_ascii_uppercase();
    items.retain(|s| s.name.to_ascii_uppercase().starts_with(&prefix));
    items.sort_by_key(|s| s.name.to_ascii_uppercase());
    items.truncate(if show_all { 48 } else { 24 });
    Ok(Suggestions { items, hint, stamp })
}

pub fn outline(source: &str) -> Vec<Symbol> {
    let mut items = Index::parse(source).outline;
    items.truncate(256);
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    fn picks(src: &str, other: &[String]) -> Vec<String> {
        let text: Vec<u16> = src.encode_utf16().collect();
        suggest(&text, text.len(), other, false)
            .unwrap()
            .items
            .into_iter()
            .map(|s| s.name)
            .collect()
    }
    #[test]
    fn api_prefix() {
        assert!(picks("GuiWindowO", &[]).contains(&"GuiWindowOpen".into()));
    }
    #[test]
    fn scopes_and_shadowing() {
        let text =
            "Dim total As Integer\nSub Work(p As Integer)\nBlock\nDim temp As String\nEnd Block\nPrint t";
        assert!(picks(text, &[]).contains(&"total".into()));
        assert!(!picks(text, &[]).contains(&"temp".into()));
        let text =
            "Sub Work(p As Integer)\nDim items As List\nBlock\nDim items As Dictionary\nitems.";
        assert!(picks(text, &[]).contains(&"ContainsKey".into()));
        assert!(!picks(text, &[]).contains(&"Insert".into()));
    }
    #[test]
    fn local_and_member_completion() {
        assert!(picks("Dim items As List\nitems.Co", &[]).contains(&"Count".into()));
        assert!(
            picks("Sub Work(parameter As Integer)\nPrint par", &[]).contains(&"parameter".into())
        );
        let text =
            "Class Counter\nValue As Integer\nSub Reset()\nEnd Sub\nEnd Class\nDim c As Counter\nc.";
        assert!(picks(text, &[]).contains(&"Reset".into()));
        assert!(picks(text, &[]).contains(&"Value".into()));
    }
    #[test]
    fn open_module_and_signature() {
        let other = vec![
            "Module MathUtil\nFunction Add(a As Integer, b As Integer) As Integer\nReturn a+b\nEnd Function\nEnd Module".into()
        ];
        assert!(picks("Import \"math.bas\"\nPrint MathUtil.A", &other).contains(&"Add".into()));
        let text: Vec<u16> = "Print MathUtil.Add(1, ".encode_utf16().collect();
        let result = suggest(&text, text.len(), &other, false).unwrap();
        assert!(result.hint.contains("Arg 2"));
    }
    #[test]
    fn ignores_comments_strings_and_utf16() {
        assert!(picks("Print \"GuiWin", &[]).is_empty());
        assert!(picks("' GuiWin", &[]).is_empty());
        assert!(picks("REM GuiWin", &[]).is_empty());
        let t: Vec<u16> = "Print \"한글😀\"\nGuiWin".encode_utf16().collect();
        let c = context(&t, t.len()).unwrap();
        assert_eq!(String::from_utf16_lossy(&t[c.start..c.end]), "GuiWin");
    }
    #[test]
    fn outline_line_numbers() {
        let items = outline("\r\nModule M\r\nSub A()\r\nEnd Sub\r\nEnd Module");
        assert!(items.iter().any(|s| s.name == "A" && s.line == 3));
    }
}
