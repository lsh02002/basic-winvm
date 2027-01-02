use super::{
    collection::Collection,
    debugger::{Breakpoint, DebugClient},
    BasicType, Op, Value, Vm, VmStatus,
};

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
    pub(super) fn execute_studio_debugger(&mut self, op: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 || self.debugger.is_some() {
            return Err("Debugger controls require the IDE main task".into());
        }
        match op {
            Op::StudioDebugStart => {
                let list = list_id(self.pop()?)?;
                let path = self.pop_text()?;
                let Some(Collection::List(values)) = self.collections.get(list) else {
                    return Err("Invalid breakpoint List".into());
                };
                if values.len() % 2 != 0 || values.len() > 512 {
                    return Err("Invalid breakpoint List".into());
                }
                let mut breaks: Vec<Breakpoint> = Vec::new();
                for pair in values.chunks_exact(2) {
                    let (Value::Text(file), Value::Number(line)) = (&pair[0], &pair[1]) else {
                        return Err("Expected breakpoint file and line".into());
                    };
                    if !line.is_finite()
                        || line.fract() != 0.0
                        || !(1.0..=u32::MAX as f64).contains(line)
                    {
                        return Err("Invalid breakpoint line".into());
                    }
                    breaks.push((
                        std::fs::canonicalize(file).map_err(|e| e.to_string())?,
                        *line as usize,
                    ));
                }
                if self.debug_client.is_some() {
                    return Err("Stop the existing debugger first".into());
                }
                self.debug_client = Some(DebugClient::start(std::path::Path::new(&path), &breaks)?);
            }
            Op::StudioDebugCommand => {
                let command = self.pop_text()?;
                self.debug_client
                    .as_mut()
                    .ok_or("No debug session")?
                    .send(&command)?;
            }
            Op::StudioDebugPoll => {
                let list = list_id(self.pop()?)?;
                if !matches!(self.collections.get(list), Some(Collection::List(_))) {
                    return Err("Invalid debug result List".into());
                }
                let update = match self.debug_client.as_mut() {
                    Some(client) => client.poll()?,
                    None => None,
                };
                let changed = update.is_some();
                if let Some(values) = update {
                    let terminal = matches!(values.first(), Some(Value::Text(s)) if s == "Finished" || s == "Error");
                    if let Some(Collection::List(dest)) = self.collections.get_mut(list) {
                        *dest = values;
                    }
                    if terminal {
                        self.debug_client = None;
                    }
                }
                self.stack.push(Value::Boolean(changed));
            }
            Op::StudioDebugStop => {
                self.debug_client = None;
            }
            Op::GuiEditorCurrentLine => {
                #[cfg(not(windows))]
                return Err("CodeEditor requires Windows".into());
                #[cfg(windows)]
                {
                    let n = self.pop_number()?;
                    if !n.is_finite() || n.fract() != 0.0 || !(1.0..=32767.0).contains(&n) {
                        return Err("Invalid editor ID".into());
                    }
                    let position = self.gui.editor_position(n as u16)?;
                    let line = position
                        .strip_prefix("Ln ")
                        .and_then(|s| s.split_once(','))
                        .and_then(|(s, _)| s.parse::<u32>().ok())
                        .ok_or("Cannot read current editor line")?;
                    self.stack.push(Value::Number(line as f64));
                }
            }
            _ => return Err("Invalid debugger opcode".into()),
        }
        Ok(VmStatus::Running)
    }
}
