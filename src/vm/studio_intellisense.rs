use super::{Op, Vm, VmStatus};

#[cfg(windows)]
use super::{collection::Collection, BasicType, Value};

#[cfg(windows)]
fn id(n: f64) -> Result<u16, String> {
    if n.is_finite() && n.fract() == 0.0 && (1.0..=32767.0).contains(&n) {
        Ok(n as u16)
    } else {
        Err("Invalid editor ID".into())
    }
}

#[cfg(windows)]
fn list_id(value: Value) -> Result<usize, String> {
    if let Value::Collection {
        kind: BasicType::List,
        id: Some(id),
    } = value
    {
        Ok(id)
    } else {
        Err("Expected initialized List".into())
    }
}

impl Vm {
    pub(super) fn execute_studio_intellisense(&mut self, op: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("Studio requires main task".into());
        }

        #[cfg(not(windows))]
        {
            let _ = op;
            Err("CodeEditor requires Windows".into())
        }

        #[cfg(windows)]
        {
            match op {
                Op::GuiEditorSuggest => {
                    let Value::Boolean(show_all) = self.pop()? else {
                        return Err("Expected Boolean".into());
                    };
                    let dest = list_id(self.pop()?)?;
                    let sources = list_id(self.pop()?)?;
                    let editor = id(self.pop_number()?)?;
                    if sources == dest {
                        return Err("Sources and results must be separate Lists".into());
                    }
                    let Some(Collection::List(src)) = self.collections.get(sources) else {
                        return Err("Invalid sources List".into());
                    };
                    let mut other = Vec::new();
                    let mut bytes = 0usize;
                    let budget = if show_all { 512 * 1024 } else { 128 * 1024 };
                    // Only open documents are analyzed. No disk I/O on each key.
                    for value in src.iter().take(15) {
                        let Value::Text(text) = value else {
                            return Err("Expected source String in List".into());
                        };
                        if bytes.saturating_add(text.len()) > budget {
                            continue;
                        }
                        bytes += text.len();
                        other.push(text.clone());
                    }
                    let result = self.gui.editor_suggest(editor, &other, show_all)?;
                    let mut rows = Vec::new();
                    for s in result.items {
                        rows.push(Value::Text(s.name));
                        rows.push(Value::Text(s.kind.into()));
                        rows.push(Value::Text(s.detail));
                        rows.push(Value::Text(result.stamp.clone()));
                    }
                    let Some(Collection::List(items)) = self.collections.get_mut(dest) else {
                        return Err("Invalid results List".into());
                    };
                    *items = rows;
                    self.stack.push(Value::Text(result.hint));
                }
                Op::GuiEditorComplete => {
                    let stamp = self.pop_text()?;
                    let name = self.pop_text()?;
                    let editor = id(self.pop_number()?)?;
                    self.gui.editor_complete(editor, &name, &stamp)?;
                }
                Op::GuiEditorOutline => {
                    let dest = list_id(self.pop()?)?;
                    let editor = id(self.pop_number()?)?;
                    let mut rows = Vec::new();
                    for s in self.gui.editor_outline(editor)? {
                        rows.push(Value::Text(s.name));
                        rows.push(Value::Text(s.kind.into()));
                        rows.push(Value::Text(s.detail));
                        rows.push(Value::Number(s.line as f64));
                    }
                    let Some(Collection::List(items)) = self.collections.get_mut(dest) else {
                        return Err("Invalid outline List".into());
                    };
                    *items = rows;
                }
                _ => {
                    return Err("Invalid IntelliSense opcode".into());
                }
            }
            Ok(VmStatus::Running)
        }
    }
}
