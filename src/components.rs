// Platform-neutral reusable GUI descriptions; .bwc files contain data only.
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_FILE: usize = 512 * 1024;
const MAX_PARTS: usize = 128;
const MAX_TEMPLATES: usize = 64;
const MAX_OFFSET: u16 = 1023;
const MAX_ITEMS: usize = 128;
const MAX_TOTAL_ITEMS: usize = 512;
static SAVE_ID: AtomicU64 = AtomicU64::new(0);

fn name(s: &str) -> Result<String, String> {
    if s.is_empty()
        || s.len() > 64
        || (!s.as_bytes()[0].is_ascii_alphabetic() && s.as_bytes()[0] != b'_')
        || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("Component names must be identifiers of 1 to 64 ASCII characters".into());
    }
    Ok(s.to_ascii_uppercase())
}

fn text(s: &str) -> Result<(), String> {
    if s.len() > 1024 || s.contains('\0') {
        return Err("Invalid component text (limit 1024 bytes)".into());
    }
    Ok(())
}

fn kind(s: &str) -> Result<String, String> {
    let s = s.to_ascii_uppercase();
    if matches!(
        s.as_str(),
        "LABEL"
            | "BUTTON"
            | "TEXTBOX"
            | "CHECKBOX"
            | "COMBOBOX"
            | "LISTBOX"
            | "RADIOBUTTON"
            | "PROGRESSBAR"
            | "GROUPBOX"
            | "DATAGRID"
            | "TREEVIEW"
            | "TABCONTROL"
            | "TOOLBAR"
            | "STATUSBAR"
            | "DATEPICKER"
            | "IMAGEBOX"
            | "MULTILINETEXTBOX"
            | "PASSWORDBOX"
            | "PANEL"
            | "RICHTEXTBOX"
            | "HSCROLLBAR"
            | "VSCROLLBAR"
            | "CANVAS"
            | "CODEEDITOR"
    ) {
        Ok(s)
    } else {
        Err(format!("Unsupported component control: {s}"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    Anchor(String),
    Dock(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) offset: u16,
    pub(crate) parent: u16,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) text: String,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) layout: Option<Layout>,
    pub(crate) enabled: bool,
    pub(crate) visible: bool,
    pub(crate) items: Vec<String>,
    pub(crate) columns: Vec<(String, i32)>,
    pub(crate) value: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Template {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) parts: Vec<Part>,
}

fn size(n: i32) -> bool {
    (1..=8192).contains(&n)
}

impl Template {
    pub(crate) fn new(w: i32, h: i32) -> Result<Self, String> {
        if !size(w) || !size(h) {
            return Err("Component size must be 1 to 8192".into());
        }
        Ok(Self {
            w,
            h,
            parts: Vec::new(),
        })
    }

    pub(crate) fn add(
        &mut self,
        parent: u16,
        offset: u16,
        part: &str,
        control: &str,
        caption: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> Result<(), String> {
        let part = name(part)?;
        let control = kind(control)?;
        text(caption)?;
        if offset == 0
            || offset > MAX_OFFSET
            || part == "ROOT"
            || self
                .parts
                .iter()
                .any(|p| p.name == part || p.offset == offset)
        {
            return Err("Duplicate or invalid component part name/offset".into());
        }
        if self.parts.len() >= MAX_PARTS {
            return Err("Too many component parts".into());
        }
        if !(0..=8192).contains(&x) || !(0..=8192).contains(&y) || !size(w) || !size(h) {
            return Err("Invalid component control bounds".into());
        }
        // Parents must be declared first, so a cycle is impossible.
        let mut ancestor = parent;
        let mut depth = 0;
        while ancestor != 0 {
            let p = self
                .parts
                .iter()
                .find(|p| p.offset == ancestor)
                .ok_or("Declare component parent before its children")?;
            if !matches!(p.kind.as_str(), "PANEL" | "GROUPBOX") {
                return Err("Component parent must be Panel or GroupBox".into());
            }
            depth += 1;
            if depth >= 16 {
                return Err("Component nesting is too deep".into());
            }
            ancestor = p.parent;
        }
        self.parts.push(Part {
            offset,
            parent,
            name: part,
            kind: control,
            text: caption.to_owned(),
            x,
            y,
            w,
            h,
            layout: None,
            enabled: true,
            visible: true,
            items: Vec::new(),
            columns: Vec::new(),
            value: None,
        });
        Ok(())
    }

    fn part_index(&self, part: &str) -> Result<usize, String> {
        let key = name(part)?;
        self.parts
            .iter()
            .position(|p| p.name == key)
            .ok_or_else(|| format!("Unknown component part: {part}"))
    }

    pub(crate) fn layout(&mut self, part: &str, mode: &str, value: &str) -> Result<(), String> {
        let i = self.part_index(part)?;
        let value = value.trim().to_ascii_uppercase();
        let rule = match mode.to_ascii_uppercase().as_str() {
            "NONE" => None,
            "ANCHOR" => {
                if value != "NONE"
                    && !value
                        .split(',')
                        .all(|s| matches!(s.trim(), "LEFT" | "TOP" | "RIGHT" | "BOTTOM"))
                {
                    return Err("Invalid component anchor".into());
                }
                Some(Layout::Anchor(value))
            }
            "DOCK" => {
                if !matches!(
                    value.as_str(),
                    "LEFT" | "TOP" | "RIGHT" | "BOTTOM" | "FILL" | "NONE"
                ) {
                    return Err("Invalid component dock".into());
                }
                if value == "FILL"
                    && self.parts.iter().enumerate().any(|(j, p)| {
                        i != j
                            && p.parent == self.parts[i].parent
                            && matches!(&p.layout, Some(Layout::Dock(v)) if v == "FILL")
                    })
                {
                    return Err("Only one Fill is allowed per component parent".into());
                }
                if value == "NONE" {
                    None
                } else {
                    Some(Layout::Dock(value))
                }
            }
            _ => return Err("Component layout must be Anchor, Dock or None".into()),
        };
        self.parts[i].layout = rule;
        Ok(())
    }

    pub(crate) fn options(
        &mut self,
        part: &str,
        enabled: bool,
        visible: bool,
    ) -> Result<(), String> {
        let i = self.part_index(part)?;
        self.parts[i].enabled = enabled;
        self.parts[i].visible = visible;
        Ok(())
    }

    fn check_item_limit(&self) -> Result<(), String> {
        if self
            .parts
            .iter()
            .map(|p| p.items.len() + p.columns.len())
            .sum::<usize>()
            >= MAX_TOTAL_ITEMS
        {
            return Err("Too many component items and columns".into());
        }
        Ok(())
    }

    pub(crate) fn item(&mut self, part: &str, value: &str) -> Result<(), String> {
        text(value)?;
        self.check_item_limit()?;
        let i = self.part_index(part)?;
        let p = &mut self.parts[i];
        if !matches!(p.kind.as_str(), "COMBOBOX" | "LISTBOX" | "TABCONTROL") {
            return Err("Component items require ComboBox, ListBox or TabControl".into());
        }
        if p.items.len() >= MAX_ITEMS {
            return Err("Too many items".into());
        }
        p.items.push(value.into());
        Ok(())
    }

    pub(crate) fn column(&mut self, part: &str, caption: &str, width: i32) -> Result<(), String> {
        text(caption)?;
        self.check_item_limit()?;
        let i = self.part_index(part)?;
        let p = &mut self.parts[i];
        if p.kind != "DATAGRID" || p.columns.len() >= 128 || !size(width) {
            return Err("Invalid component DataGrid column".into());
        }
        p.columns.push((caption.into(), width));
        Ok(())
    }

    pub(crate) fn value(&mut self, part: &str, value: i32) -> Result<(), String> {
        let i = self.part_index(part)?;
        let p = &self.parts[i];
        let valid = match p.kind.as_str() {
            "CHECKBOX" | "RADIOBUTTON" => (0..=1).contains(&value),
            "PROGRESSBAR" | "HSCROLLBAR" | "VSCROLLBAR" => (0..=100).contains(&value),
            "COMBOBOX" | "LISTBOX" => value >= -1 && value < p.items.len() as i32,
            "TABCONTROL" => value >= 0 && value < p.items.len() as i32,
            _ => false,
        };
        if !valid {
            return Err("Invalid initial value for component control".into());
        }
        if p.kind == "RADIOBUTTON"
            && value == 1
            && self.parts.iter().enumerate().any(|(j, other)| {
                i != j
                    && other.parent == p.parent
                    && other.kind == "RADIOBUTTON"
                    && other.value == Some(1)
            })
        {
            return Err("Only one radio button per parent can be checked".into());
        }
        self.parts[i].value = Some(value);
        Ok(())
    }

    pub(crate) fn id(&self, base: u16, part: &str) -> Result<u16, String> {
        if part.eq_ignore_ascii_case("ROOT") {
            return actual_id(base, 0);
        }
        actual_id(base, self.parts[self.part_index(part)?].offset)
    }

    pub(crate) fn ids(&self, base: u16) -> Result<Vec<u16>, String> {
        let mut ids = vec![actual_id(base, 0)?];
        for p in &self.parts {
            ids.push(actual_id(base, p.offset)?);
        }
        Ok(ids)
    }

    // Versioned, inspectable text format. Only captions and item strings are
    // hex-encoded, so tabs/newlines/Unicode are preserved without code evaluation.
    pub(crate) fn encode(&self) -> Result<String, String> {
        let mut out = format!("BWC1\n{}\t{}\n", self.w, self.h);
        for p in &self.parts {
            out.push_str(&format!(
                "C\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                p.parent,
                p.offset,
                p.name,
                p.kind,
                hex(&p.text),
                p.x,
                p.y,
                p.w,
                p.h
            ));
            if let Some(rule) = &p.layout {
                let (mode, value) = match rule {
                    Layout::Anchor(v) => ("ANCHOR", v),
                    Layout::Dock(v) => ("DOCK", v),
                };
                out.push_str(&format!("L\t{}\t{mode}\t{value}\n", p.name));
            }
            out.push_str(&format!(
                "O\t{}\t{}\t{}\n",
                p.name, p.enabled as u8, p.visible as u8
            ));
            for value in &p.items {
                out.push_str(&format!("I\t{}\t{}\n", p.name, hex(value)));
            }
            for (caption, width) in &p.columns {
                out.push_str(&format!("G\t{}\t{}\t{width}\n", p.name, hex(caption)));
            }
            if let Some(value) = p.value {
                out.push_str(&format!("V\t{}\t{value}\n", p.name));
            }
        }
        if out.len() > MAX_FILE {
            return Err("Component file exceeds 512 KiB".into());
        }
        Ok(out)
    }

    pub(crate) fn decode(source: &str) -> Result<Self, String> {
        if source.len() > MAX_FILE {
            return Err("Component file exceeds 512 KiB".into());
        }
        let mut lines = source.lines();
        if lines.next() != Some("BWC1") {
            return Err("Unsupported component file version".into());
        }
        let (w, h) = lines
            .next()
            .and_then(|s| s.split_once('\t'))
            .ok_or("Missing component size")?;
        let mut t = Self::new(number(w)?, number(h)?)?;
        let mut seen = HashSet::new();
        for (i, line) in lines.enumerate() {
            let f: Vec<_> = line.split('\t').collect();
            let result = (|| -> Result<(), String> {
                match f.as_slice() {
                    ["C", parent, id, part, control, caption, x, y, w, h] => t.add(
                        number(parent)?,
                        number(id)?,
                        part,
                        control,
                        &unhex(caption)?,
                        number(x)?,
                        number(y)?,
                        number(w)?,
                        number(h)?,
                    ),
                    ["L", part, mode, value] => {
                        if !seen.insert(("L", name(part)?)) {
                            return Err("Duplicate layout".into());
                        }
                        t.layout(part, mode, value)
                    }
                    ["O", part, enabled, visible] => {
                        if !seen.insert(("O", name(part)?)) {
                            return Err("Duplicate options".into());
                        }
                        t.options(part, bit(enabled)?, bit(visible)?)
                    }
                    ["I", part, value] => t.item(part, &unhex(value)?),
                    ["G", part, caption, width] => t.column(part, &unhex(caption)?, number(width)?),
                    ["V", part, value] => {
                        if !seen.insert(("V", name(part)?)) {
                            return Err("Duplicate initial value".into());
                        }
                        t.value(part, number(value)?)
                    }
                    _ => Err("Invalid component record".into()),
                }
            })();
            result.map_err(|e| format!("component line {}: {e}", i + 3))?;
        }
        Ok(t)
    }
}

pub(crate) fn actual_id(base: u16, offset: u16) -> Result<u16, String> {
    if base == 0 {
        return Err("Component base ID must be positive".into());
    }
    let id = base.checked_add(offset).ok_or("Component ID overflow")?;
    if id > 32767 {
        return Err("Component ID exceeds 32767".into());
    }
    Ok(id)
}

fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "Invalid component number".into())
}
fn bit(s: &str) -> Result<bool, String> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("Invalid component option".into()),
    }
}
fn hex(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 15) as usize] as char);
    }
    out
}
fn unhex(s: &str) -> Result<String, String> {
    if s.len() > 2048 || s.len() % 2 != 0 {
        return Err("Invalid component text encoding".into());
    }
    fn nibble(b: u8) -> Result<u8, String> {
        match b {
            b'0'..=b'9' => Ok(b - b'0'),
            b'a'..=b'f' => Ok(b - b'a' + 10),
            b'A'..=b'F' => Ok(b - b'A' + 10),
            _ => Err("Invalid component text encoding".into()),
        }
    }
    let mut bytes = Vec::new();
    for pair in s.as_bytes().chunks_exact(2) {
        bytes.push((nibble(pair[0])? << 4) | nibble(pair[1])?);
    }
    let decoded = String::from_utf8(bytes).map_err(|_| "Component text must be UTF-8")?;
    text(&decoded)?;
    Ok(decoded)
}

#[derive(Default)]
pub(crate) struct Library(BTreeMap<String, Template>);

impl Library {
    pub(crate) fn get(&self, key: &str) -> Result<&Template, String> {
        self.0
            .get(&name(key)?)
            .ok_or_else(|| format!("Unknown component: {key}"))
    }
    pub(crate) fn get_mut(&mut self, key: &str) -> Result<&mut Template, String> {
        self.0
            .get_mut(&name(key)?)
            .ok_or_else(|| format!("Unknown component: {key}"))
    }
    // Defining/loading the same name explicitly replaces its description,
    // not any native instances which were already mounted.
    pub(crate) fn insert(&mut self, key: &str, template: Template) -> Result<(), String> {
        let key = name(key)?;
        if !self.0.contains_key(&key) && self.0.len() >= MAX_TEMPLATES {
            return Err("Too many component templates".into());
        }
        self.0.insert(key, template);
        Ok(())
    }
    pub(crate) fn remove(&mut self, key: &str) -> Result<(), String> {
        self.0
            .remove(&name(key)?)
            .ok_or_else(|| format!("Unknown component: {key}"))?;
        Ok(())
    }
}

fn check_path(path: &Path) -> Result<(), String> {
    if !path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("bwc"))
    {
        return Err("Expected a .bwc component file".into());
    }
    Ok(())
}

pub(crate) fn load(path: &Path) -> Result<Template, String> {
    check_path(path)?;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take((MAX_FILE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_FILE {
        return Err("Component file exceeds 512 KiB".into());
    }
    let source = String::from_utf8(bytes).map_err(|_| "Invalid component UTF-8")?;
    Template::decode(&source)
}

pub(crate) fn save(path: &Path, t: &Template) -> Result<(), String> {
    check_path(path)?;
    let source = t.encode()?;
    let temp = path.with_file_name(format!(
        ".bwvm-component-{}-{}.tmp",
        std::process::id(),
        SAVE_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = file
        .write_all(source.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&temp, path));
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(e.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Template {
        let mut t = Template::new(300, 180).unwrap();
        t.add(0, 1, "Panel", "Panel", "", 8, 8, 280, 160).unwrap();
        t.add(1, 2, "Submit", "Button", "저장\n\t😀", 8, 8, 90, 30)
            .unwrap();
        t.add(1, 3, "Choice", "ComboBox", "", 8, 42, 120, 100)
            .unwrap();
        t.item("choice", "Apple").unwrap();
        t.value("choice", 0).unwrap();
        t.layout("submit", "anchor", "left,top").unwrap();
        t.options("submit", false, true).unwrap();
        t
    }
    #[test]
    fn packaged_component_fixture_loads() {
        let t = Template::decode(include_str!("../examples/modern/contact_card.bwc")).unwrap();
        assert_eq!(t.id(100, "Submit").unwrap(), 105);
        assert_eq!(t.id(500, "Submit").unwrap(), 505);
        assert_eq!(t.parts.len(), 7);
        assert_eq!(Template::decode(&t.encode().unwrap()).unwrap(), t);
    }
    #[test]
    fn roundtrip_preserves_nested_unicode_and_options() {
        let t = sample();
        assert_eq!(Template::decode(&t.encode().unwrap()).unwrap(), t);
        assert_eq!(
            Template::decode(&t.encode().unwrap().replace('\n', "\r\n")).unwrap(),
            t
        );
    }
    #[test]
    fn component_file_save_replace_load() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "bwvm-component-test-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("sample.bwc");
        let mut t = sample();
        let result = (|| -> Result<(), String> {
            save(&path, &t)?;
            assert_eq!(load(&path)?, t);
            t.options("submit", true, false)?;
            save(&path, &t)?;
            assert_eq!(load(&path)?, t);
            Ok(())
        })();
        fs::remove_dir_all(dir).unwrap();
        result.unwrap();
    }

    #[test]
    fn independent_id_ranges_and_invalid_ids() {
        let t = sample();
        assert_eq!(t.id(100, "Submit").unwrap(), 102);
        assert_eq!(t.id(200, "submit").unwrap(), 202);
        assert_eq!(t.id(200, "root").unwrap(), 200);
        assert!(t.ids(32766).is_err());
        assert!(t.ids(0).is_err());
    }
    #[test]
    fn validation_rejects_invalid_parent_duplicates_and_fill() {
        let mut t = sample();
        assert!(t.add(2, 4, "Child", "Label", "", 0, 0, 10, 10).is_err());
        assert!(t.add(0, 2, "Other", "Label", "", 0, 0, 10, 10).is_err());
        assert!(t.add(0, 10, "SUBMIT", "Label", "", 0, 0, 10, 10).is_err());
        assert!(t.add(99, 4, "Child", "Label", "", 0, 0, 10, 10).is_err());
        assert!(t.value("choice", 5).is_err());
        t.layout("submit", "dock", "fill").unwrap();
        assert!(t.layout("choice", "dock", "fill").is_err());
        assert!(Template::decode("BWC2\n1\t1\n").is_err());
        assert!(Template::decode("BWC1\n1\t1\nI\tmissing\t00\n").is_err());
        assert!(Template::decode("BWC1\n1\t1\nC\t0\t1\tA\tLABEL\tzz\t0\t0\t1\t1\n").is_err());
    }
}
