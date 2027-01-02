use super::{collection::Collection, BasicType, Op, Value, Vm, VmStatus};
use crate::package::{self, BuildOptions};
use std::path::{Path, PathBuf};

fn boolean(value: Value) -> Result<bool, String> {
    match value {
        Value::Boolean(v) => Ok(v),
        _ => Err("Expected Boolean".into()),
    }
}

impl Vm {
    pub(super) fn execute_studio_build(&mut self, op: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("EXE Builder requires the main task".into());
        }
        match op {
            Op::StudioBuildExe => {
                let force = boolean(self.pop()?)?;
                let list = self.pop()?;
                let gui = boolean(self.pop()?)?;
                let output = self.pop_text()?;
                let source = self.pop_text()?;
                let Value::Collection {
                    kind: BasicType::List,
                    id: Some(id),
                } = list
                else {
                    return Err("Expected initialized deployment List".into());
                };
                let Some(Collection::List(items)) = self.collections.get(id) else {
                    return Err("Invalid deployment List".into());
                };
                if items.len() % 2 != 0 || items.len() > 128 {
                    return Err("Expected up to 64 source/destination asset pairs".into());
                }
                let mut assets = Vec::new();
                for pair in items.chunks_exact(2) {
                    let (Value::Text(src), Value::Text(dest)) = (&pair[0], &pair[1]) else {
                        return Err("Asset paths must be strings".into());
                    };
                    assets.push((PathBuf::from(src), PathBuf::from(dest)));
                }
                let options = BuildOptions {
                    gui,
                    force,
                    assets,
                    ..BuildOptions::default()
                };
                let n = package::build_current(Path::new(&source), Path::new(&output), &options)?;
                self.stack.push(Value::Number(n as f64));
            }
            Op::StudioInspectExe => {
                let path = self.pop_text()?;
                self.stack
                    .push(Value::Text(package::inspect(Path::new(&path))?));
            }
            _ => return Err("Invalid EXE Builder opcode".into()),
        }
        Ok(VmStatus::Running)
    }
}
