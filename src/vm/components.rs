use super::{collection::Collection, BasicType, Op, Value, Vm, VmStatus};
use crate::components::{self, Template};
use std::path::Path;

fn int(n: f64, min: i32, max: i32) -> Result<i32, String> {
    if !n.is_finite() || n.fract() != 0.0 || n < min as f64 || n > max as f64 {
        return Err(format!("Expected integer from {min} to {max}"));
    }
    Ok(n as i32)
}
fn boolean(value: Value) -> Result<bool, String> {
    match value {
        Value::Boolean(b) => Ok(b),
        _ => Err("Expected Boolean".into()),
    }
}
fn list_id(value: Value) -> Result<usize, String> {
    match value {
        Value::Collection {
            kind: BasicType::List,
            id: Some(id),
        } => Ok(id),
        _ => Err("Expected initialized List".into()),
    }
}

impl Vm {
    pub(super) fn execute_components(&mut self, op: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("Components require the main task".into());
        }
        use Op::*;
        match op {
            GuiComponentDefine => {
                let h = int(self.pop_number()?, 1, 8192)?;
                let w = int(self.pop_number()?, 1, 8192)?;
                let name = self.pop_text()?;
                self.components.insert(&name, Template::new(w, h)?)?;
            }
            GuiComponentAdd => {
                let h = int(self.pop_number()?, 1, 8192)?;
                let w = int(self.pop_number()?, 1, 8192)?;
                let y = int(self.pop_number()?, 0, 8192)?;
                let x = int(self.pop_number()?, 0, 8192)?;
                let caption = self.pop_text()?;
                let kind = self.pop_text()?;
                let part = self.pop_text()?;
                let offset = int(self.pop_number()?, 1, 1023)? as u16;
                let parent = int(self.pop_number()?, 0, 1023)? as u16;
                let name = self.pop_text()?;
                self.components
                    .get_mut(&name)?
                    .add(parent, offset, &part, &kind, &caption, x, y, w, h)?;
            }
            GuiComponentLayout => {
                let value = self.pop_text()?;
                let mode = self.pop_text()?;
                let part = self.pop_text()?;
                let name = self.pop_text()?;
                self.components
                    .get_mut(&name)?
                    .layout(&part, &mode, &value)?;
            }
            GuiComponentOptions => {
                let visible = boolean(self.pop()?)?;
                let enabled = boolean(self.pop()?)?;
                let part = self.pop_text()?;
                let name = self.pop_text()?;
                self.components
                    .get_mut(&name)?
                    .options(&part, enabled, visible)?;
            }
            GuiComponentItem => {
                let value = self.pop_text()?;
                let part = self.pop_text()?;
                let name = self.pop_text()?;
                self.components.get_mut(&name)?.item(&part, &value)?;
            }
            GuiComponentColumn => {
                let width = int(self.pop_number()?, 1, 8192)?;
                let caption = self.pop_text()?;
                let part = self.pop_text()?;
                let name = self.pop_text()?;
                self.components
                    .get_mut(&name)?
                    .column(&part, &caption, width)?;
            }
            GuiComponentValue => {
                let value = int(self.pop_number()?, -1, 32767)?;
                let part = self.pop_text()?;
                let name = self.pop_text()?;
                self.components.get_mut(&name)?.value(&part, value)?;
            }
            GuiComponentSave => {
                let path = self.pop_text()?;
                let name = self.pop_text()?;
                components::save(Path::new(&path), self.components.get(&name)?)?;
            }
            GuiComponentLoad => {
                let path = self.pop_text()?;
                let name = self.pop_text()?;
                let template = components::load(Path::new(&path))?;
                self.components.insert(&name, template)?;
            }
            GuiComponentDrop => {
                let name = self.pop_text()?;
                self.components.remove(&name)?;
            }
            GuiComponentMount => {
                #[cfg(not(windows))]
                return Err("Native component mounting requires Windows".into());
                #[cfg(windows)]
                {
                    let y = int(self.pop_number()?, 0, 8192)?;
                    let x = int(self.pop_number()?, 0, 8192)?;
                    let base = int(self.pop_number()?, 1, 32767)? as u16;
                    let parent = int(self.pop_number()?, 0, 32767)? as u16;
                    let name = self.pop_text()?;
                    let t = self.components.get(&name)?;
                    self.gui.mount_component(t, parent, base, x, y)?;
                }
            }
            GuiComponentId => {
                let part = self.pop_text()?;
                let base = int(self.pop_number()?, 1, 32767)? as u16;
                let name = self.pop_text()?;
                let id = self.components.get(&name)?.id(base, &part)?;
                self.stack.push(Value::Number(id as f64));
            }
            GuiComponentWidth | GuiComponentHeight => {
                let name = self.pop_text()?;
                let t = self.components.get(&name)?;
                let n = if op == GuiComponentWidth { t.w } else { t.h };
                self.stack.push(Value::Number(n as f64));
            }
            GuiComponentDescribe => {
                let dest = list_id(self.pop()?)?;
                let name = self.pop_text()?;
                let mut values = Vec::new();
                for p in &self.components.get(&name)?.parts {
                    values.extend([
                        Value::Text(p.name.clone()),
                        Value::Text(p.kind.clone()),
                        Value::Number(p.offset as f64),
                        Value::Number(p.parent as f64),
                    ]);
                }
                let Some(Collection::List(rows)) = self.collections.get_mut(dest) else {
                    return Err("Invalid component description List".into());
                };
                *rows = values;
            }
            _ => return Err("Invalid component opcode".into()),
        }
        Ok(VmStatus::Running)
    }
}
