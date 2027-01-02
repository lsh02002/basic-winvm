use super::{collection::Collection, BasicType, Op, Value, Vm, VmStatus};

#[cfg(windows)]
fn control_id(n: f64) -> Result<u16, String> {
    if n.is_finite() && n.fract() == 0.0 && (1.0..=32767.0).contains(&n) {
        Ok(n as u16)
    } else {
        Err("Invalid editor control ID".into())
    }
}

impl Vm {
    pub(super) fn execute_studio_diagnostics(&mut self, op: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("Studio requires main task".into());
        }
        match op {
            Op::StudioCheckDiagnostics => {
                let list = self.pop()?;
                let path = self.pop_text()?;
                let Value::Collection {
                    kind: BasicType::List,
                    id: Some(id),
                } = list
                else {
                    return Err("Expected diagnostic List".into());
                };
                if !matches!(self.collections.get(id), Some(Collection::List(_))) {
                    return Err("Invalid diagnostic List".into());
                }
                // The compiler stops at the first error.
                let result = crate::compiler::compile_file_diagnostic(&path);
                let mut rows = Vec::new();
                let ok = match result {
                    Ok(_) => true,
                    Err(error) => {
                        rows.push(Value::Text("Error".into()));
                        rows.push(Value::Text(
                            error
                                .file
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                        ));
                        rows.push(Value::Number(error.line.unwrap_or(0) as f64));
                        // Limit UI message length, not CLI diagnostics.
                        let message = error.message.replace('\0', "\u{fffd}");
                        rows.push(Value::Text(message.chars().take(2000).collect()));
                        false
                    }
                };
                let Some(Collection::List(items)) = self.collections.get_mut(id) else {
                    return Err("Invalid diagnostic List".into());
                };
                *items = rows;
                self.stack.push(Value::Boolean(ok));
            }
            _ => {
                #[cfg(not(windows))]
                return Err("CodeEditor requires Windows".into());
                #[cfg(windows)]
                match op {
                    Op::GuiEditorGutter => {
                        let gutter = control_id(self.pop_number()?)?;
                        let editor = control_id(self.pop_number()?)?;
                        self.gui.editor_gutter(editor, gutter)?;
                    }
                    Op::GuiEditorGotoLine => {
                        let line = self.pop_number()?;
                        if !line.is_finite()
                            || line.fract() != 0.0
                            || !(1.0..=i32::MAX as f64).contains(&line)
                        {
                            return Err("Expected a positive line number".into());
                        }
                        let editor = control_id(self.pop_number()?)?;
                        self.gui.editor_goto_line(editor, line as i32)?;
                    }
                    Op::GuiEditorLineCount => {
                        let editor = control_id(self.pop_number()?)?;
                        let count = self.gui.editor_line_count(editor)?;
                        self.stack.push(Value::Number(count as f64));
                    }
                    _ => return Err("Invalid Studio diagnostics opcode".into()),
                }
            }
        }
        Ok(VmStatus::Running)
    }
}
