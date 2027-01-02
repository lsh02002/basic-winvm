use super::{Op, Vm, VmStatus};

#[cfg(windows)]
use super::Value;

#[cfg(windows)]
use crate::gui::Bounds;

#[cfg(windows)]
fn number(n: f64, min: i32, max: i32) -> Result<i32, String> {
    if !n.is_finite() || n.fract() != 0.0 || n < (min as f64) || n > (max as f64) {
        return Err(format!("Expected integer from {min} to {max}"));
    }

    Ok(n as i32)
}

#[cfg(windows)]
fn control_id(n: f64) -> Result<u16, String> {
    Ok(number(n, 1, 32767)? as u16)
}

impl Vm {
    pub(super) fn execute_layout(&mut self, opcode: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("GUI operations must run in the main task".into());
        }

        #[cfg(not(windows))]
        {
            let _ = opcode;

            Err("GUI layout requires Windows".into())
        }

        #[cfg(windows)]
        {
            use Op::*;

            match opcode {
                GuiControlAnchor | GuiControlDock => {
                    let mode = self.pop_text()?;

                    let id = control_id(self.pop_number()?)?;

                    if opcode == GuiControlAnchor {
                        self.gui.set_anchor(id, &mode)?;
                    } else {
                        self.gui.set_dock(id, &mode)?;
                    }
                }

                GuiControlMove => {
                    let h = number(self.pop_number()?, 1, 8192)?;
                    let w = number(self.pop_number()?, 1, 8192)?;
                    let y = number(self.pop_number()?, -32768, 32767)?;
                    let x = number(self.pop_number()?, -32768, 32767)?;
                    let id = control_id(self.pop_number()?)?;

                    self.gui.move_control(id, Bounds { x, y, w, h })?;
                }

                GuiControlSetEnabled | GuiControlSetVisible => {
                    let Value::Boolean(value) = self.pop()? else {
                        return Err("Expected Boolean".into());
                    };

                    let id = control_id(self.pop_number()?)?;

                    if opcode == GuiControlSetEnabled {
                        self.gui.set_control_enabled(id, value)?;
                    } else {
                        self.gui.set_control_visible(id, value)?;
                    }
                }

                GuiControlIsEnabled | GuiControlIsVisible | GuiControlFocus => {
                    let id = control_id(self.pop_number()?)?;

                    let value = match opcode {
                        GuiControlIsEnabled => self.gui.control_enabled(id)?,

                        GuiControlIsVisible => self.gui.control_visible(id)?,

                        _ => self.gui.focus_control(id)?,
                    };

                    self.stack.push(Value::Boolean(value));
                }

                GuiControlX | GuiControlY | GuiControlWidth | GuiControlHeight => {
                    let id = control_id(self.pop_number()?)?;

                    let r = self.gui.control_bounds(id)?;

                    let value = match opcode {
                        GuiControlX => r.x,
                        GuiControlY => r.y,
                        GuiControlWidth => r.w,
                        _ => r.h,
                    };

                    self.stack.push(Value::Number(value as f64));
                }

                GuiClientWidth | GuiClientHeight => {
                    let (w, h) = self.gui.client_size()?;

                    let value = if opcode == GuiClientWidth { w } else { h };

                    self.stack.push(Value::Number(value as f64));
                }

                GuiLayoutRefresh => {
                    self.gui.apply_layout()?;
                }

                _ => unreachable!("Invalid GUI layout opcode"),
            }

            Ok(VmStatus::Running)
        }
    }
}
