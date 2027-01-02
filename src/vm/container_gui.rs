use super::{Op, Vm, VmStatus};

#[cfg(windows)]
use super::Value;

#[cfg(windows)]
fn int(n: f64, min: i32, max: i32) -> Result<i32, String> {
    if !n.is_finite() || n.fract() != 0.0 || n < (min as f64) || n > (max as f64) {
        return Err(format!("Expected integer from {min} to {max}"));
    }

    Ok(n as i32)
}

#[cfg(windows)]
fn id(n: f64) -> Result<u16, String> {
    Ok(int(n, 1, 32767)? as u16)
}

#[cfg(windows)]
fn boolean(v: Value) -> Result<bool, String> {
    if let Value::Boolean(b) = v {
        Ok(b)
    } else {
        Err("Expected Boolean".into())
    }
}

impl Vm {
    pub(super) fn execute_container_gui(&mut self, opcode: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("GUI operations must run in the main task".into());
        }

        #[cfg(not(windows))]
        {
            let _ = opcode;

            Err("Container GUI requires Windows".into())
        }

        #[cfg(windows)]
        {
            use crate::gui::GuiEventKind;
            use Op::*;

            match opcode {
                GuiAddChild => {
                    let h = int(self.pop_number()?, 1, 8192)?;
                    let w = int(self.pop_number()?, 1, 8192)?;
                    let y = int(self.pop_number()?, 0, 8192)?;
                    let x = int(self.pop_number()?, 0, 8192)?;

                    let text = self.pop_text()?;
                    let child = id(self.pop_number()?)?;
                    let kind = self.pop_text()?;

                    let parent = int(self.pop_number()?, 0, 32767)? as u16;

                    self.gui
                        .add_child(parent, &kind, child, &text, x, y, w, h)?;
                }

                GuiRemoveControl => {
                    let control = id(self.pop_number()?)?;
                    let (ids, commands) = self.gui.remove_control(control)?;
                    let window = self.gui_active_id;

                    self.gui_handlers.retain(|(w, c, event), _| {
                        if *w != window {
                            return true;
                        }

                        match event {
                            GuiEventKind::MenuClick | GuiEventKind::Tick => true,
                            GuiEventKind::ToolbarClick => !commands.contains(c),

                            _ => !ids.contains(c),
                        }
                    });

                    self.gui.apply_layout()?;
                }

                GuiControlExists => {
                    let control = id(self.pop_number()?)?;
                    let exists = self.gui.control_exists(control);

                    self.stack.push(Value::Boolean(exists));
                }

                GuiControlParent => {
                    let control = id(self.pop_number()?)?;
                    let parent = self.gui.control_parent(control)?;

                    self.stack.push(Value::Number(parent as f64));
                }

                GuiScrollRange => {
                    let max = int(self.pop_number()?, 0, 32767)?;
                    let min = int(self.pop_number()?, 0, 32767)?;
                    let control = id(self.pop_number()?)?;

                    self.gui.scroll_range(control, min, max)?;
                }

                GuiScrollSet => {
                    let pos = int(self.pop_number()?, 0, 32767)?;
                    let control = id(self.pop_number()?)?;

                    self.gui.scroll_set(control, pos)?;
                }

                GuiScrollGet => {
                    let control = id(self.pop_number()?)?;
                    let pos = self.gui.scroll_get(control)?;

                    self.stack.push(Value::Number(pos as f64));
                }

                GuiEditSelect => {
                    let end = int(self.pop_number()?, -1, 1_000_000)?;
                    let start = int(self.pop_number()?, -1, 1_000_000)?;
                    let control = id(self.pop_number()?)?;

                    self.gui.edit_select(control, start, end)?;
                }

                GuiEditAction => {
                    let action = self.pop_text()?;
                    let control = id(self.pop_number()?)?;

                    self.gui.edit_action(control, &action)?;
                }

                GuiRichFormat => {
                    let underline = boolean(self.pop()?)?;
                    let italic = boolean(self.pop()?)?;
                    let bold = boolean(self.pop()?)?;
                    let color = int(self.pop_number()?, 0, 0xffffff)? as u32;
                    let size = int(self.pop_number()?, 1, 200)?;
                    let font = self.pop_text()?;
                    let control = id(self.pop_number()?)?;

                    self.gui
                        .rich_format(control, &font, size, color, bold, italic, underline)?;
                }

                GuiRichBackColor => {
                    let color = int(self.pop_number()?, 0, 0xffffff)? as u32;
                    let control = id(self.pop_number()?)?;

                    self.gui.rich_back_color(control, color)?;
                }

                _ => {
                    return Err("Invalid container GUI opcode".into());
                }
            }

            Ok(VmStatus::Running)
        }
    }
}
