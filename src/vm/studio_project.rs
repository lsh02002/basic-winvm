use super::{collection::Collection, BasicType, Op, Value, Vm, VmStatus};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAX_FILES: usize = 256;
const MAX_SCAN: usize = 20000;

fn is_basic(p: &Path) -> bool {
    p.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("bas"))
}

fn studio_path(text: &str) -> Result<PathBuf, String> {
    let p = Path::new(text);
    if !is_basic(p) {
        return Err("Expected .bas file".into());
    }
    match fs::canonicalize(p) {
        Ok(path) => {
            if !path.is_file() {
                return Err("Expected a file".into());
            }
            Ok(path)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let parent = p
                .parent()
                .filter(|s| !s.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let name = p.file_name().ok_or("Missing source name")?;
            Ok(fs::canonicalize(parent)
                .map_err(|e| e.to_string())?
                .join(name))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn path_text(p: &Path) -> Result<String, String> {
    p.to_str()
        .map(str::to_owned)
        .ok_or("Invalid Unicode path".into())
}

fn visit(
    root: &Path,
    dir: &Path,
    depth: usize,
    scanned: &mut usize,
    out: &mut Vec<(String, String)>,
) -> Result<(), String> {
    if depth > 12 {
        return Err("Project directory nesting exceeds 12".into());
    }
    for item in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let item = item.map_err(|e| e.to_string())?;
        *scanned += 1;
        if *scanned > MAX_SCAN {
            return Err("Project scan limit exceeded".into());
        }
        let kind = item.file_type().map_err(|e| e.to_string())?;
        let path = item.path();
        if kind.is_symlink() {
            continue;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if (item
                .metadata()
                .map_err(|e| e.to_string())?
                .file_attributes()
                & 0x400)
                != 0
            {
                continue; // skip reparse points, including junctions
            }
        }
        if kind.is_dir() {
            let name = item.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with('.')
                || matches!(name.as_str(), "target" | "node_modules" | "build" | "dist")
            {
                continue;
            }
            visit(root, &path, depth + 1, scanned, out)?;
        } else if kind.is_file() && is_basic(&path) {
            if out.len() >= MAX_FILES {
                return Err("Project has more than 256 BASIC files".into());
            }
            let label = path.strip_prefix(root).map_err(|e| e.to_string())?;
            out.push((path_text(label)?, path_text(&path)?));
        }
    }
    Ok(())
}

fn project_files(entry: &str) -> Result<Vec<Value>, String> {
    let entry = studio_path(entry)?;
    if !entry.is_file() {
        return Err("Project entry file does not exist".into());
    }
    let root = entry.parent().ok_or("Missing project folder")?;
    let mut items = Vec::new();
    let mut scanned = 0;
    visit(root, root, 0, &mut scanned, &mut items)?;
    items.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
    Ok(items
        .into_iter()
        .flat_map(|(label, path)| [Value::Text(label), Value::Text(path)])
        .collect())
}

#[cfg(windows)]
fn control_id(n: f64) -> Result<u16, String> {
    if !n.is_finite() || n.fract() != 0.0 || !(1.0..=32767.0).contains(&n) {
        Err("Invalid control ID".into())
    } else {
        Ok(n as u16)
    }
}

impl Vm {
    pub(super) fn execute_studio_project(&mut self, op: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("Studio requires main task".into());
        }
        match op {
            Op::StudioPath => {
                let path = studio_path(&self.pop_text()?)?;
                self.stack.push(Value::Text(path_text(&path)?));
            }
            Op::StudioPathName => {
                let text = self.pop_text()?;
                let name = Path::new(&text)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .ok_or("Missing source name")?;
                self.stack.push(Value::Text(name.to_owned()));
            }
            Op::StudioProjectFiles => {
                let list = self.pop()?;
                let entry = self.pop_text()?;
                let Value::Collection {
                    kind: BasicType::List,
                    id: Some(id),
                } = list
                else {
                    return Err("Expected List".into());
                };
                let files = project_files(&entry)?;
                let Some(Collection::List(items)) = self.collections.get_mut(id) else {
                    return Err("Invalid project file list".into());
                };
                *items = files;
            }
            _ => {
                #[cfg(not(windows))]
                return Err("Studio editor requires Windows".into());
                #[cfg(windows)]
                match op {
                    Op::GuiTabReset => {
                        let id = control_id(self.pop_number()?)?;
                        self.gui.tab_reset(id)?;
                    }
                    Op::GuiListReset => {
                        let id = control_id(self.pop_number()?)?;
                        self.gui.list_reset(id)?;
                    }
                    Op::GuiEditorFind => {
                        let text = self.pop_text()?;
                        let id = control_id(self.pop_number()?)?;
                        let found = self.gui.editor_find(id, &text)?;
                        self.stack.push(Value::Boolean(found));
                    }
                    Op::GuiEditorReplaceAll => {
                        let replacement = self.pop_text()?;
                        let text = self.pop_text()?;
                        let id = control_id(self.pop_number()?)?;
                        let count = self.gui.editor_replace_all(id, &text, &replacement)?;
                        self.stack.push(Value::Number(count as f64));
                    }
                    Op::GuiEditorIndent => {
                        let id = control_id(self.pop_number()?)?;
                        self.gui.editor_indent(id)?;
                    }
                    Op::GuiEditorLockClose => self.gui.editor_lock_close()?,
                    _ => {
                        return Err("Invalid Studio project opcode".into());
                    }
                }
            }
        }
        Ok(VmStatus::Running)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn non_basic_paths_rejected() {
        assert!(studio_path("test.txt").is_err());
    }

    #[test]
    fn enumerate_nested_basic_sources() {
        let root = std::env::temp_dir().join(format!(
            "bwvm-project-test-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("modules")).unwrap();
        fs::create_dir_all(root.join("target")).unwrap();
        fs::write(root.join("main.bas"), "Print 1").unwrap();
        fs::write(root.join("modules").join("util.bas"), "").unwrap();
        fs::write(root.join("target").join("ignore.bas"), "").unwrap();
        fs::write(root.join("ignore.txt"), "").unwrap();
        let result = project_files(root.join("main.bas").to_str().unwrap());
        fs::remove_dir_all(&root).unwrap();
        let files = result.unwrap();
        assert_eq!(files.len(), 4);
        assert_eq!(files[0], Value::Text("main.bas".into()));
        assert!(matches!(&files[2], Value::Text(s) if s.ends_with("util.bas")));
    }
}
