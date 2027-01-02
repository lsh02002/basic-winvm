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
fn xy(n: f64) -> Result<i32, String> {
    int(n, -32768, 32767)
}

#[cfg(windows)]
fn rgb(n: f64) -> Result<u32, String> {
    Ok(int(n, 0, 0xffffff)? as u32)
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
    pub(super) fn execute_designer_gui(&mut self, opcode: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("GUI operations must run in main task".into());
        }

        #[cfg(not(windows))]
        {
            let _ = opcode;

            Err("Designer GUI requires Windows".into())
        }

        #[cfg(windows)]
        {
            use Op::*;

            match opcode {
                GuiEventX | GuiEventY | GuiEventButton | GuiEventButtons | GuiEventKey
                | GuiEventScreenX | GuiEventScreenY => {
                    let (window, _) = self.gui_event_source().ok_or("No active GUI event")?;

                    let data = self.gui_window_mut(window)?.event_input()?;

                    let value = match opcode {
                        GuiEventX => data.x,
                        GuiEventY => data.y,

                        GuiEventButton => data.button,
                        GuiEventButtons => data.buttons,

                        GuiEventKey => data.key,

                        GuiEventScreenX => data.screen_x,

                        _ => data.screen_y,
                    };

                    self.stack.push(Value::Number(value as f64));
                }

                GuiCanvasClear => {
                    let c = rgb(self.pop_number()?)?;

                    let control = id(self.pop_number()?)?;

                    self.gui.canvas_clear(control, c)?;
                }

                GuiCanvasLine => {
                    let width = int(self.pop_number()?, 1, 64)?;

                    let c = rgb(self.pop_number()?)?;

                    let y2 = xy(self.pop_number()?)?;
                    let x2 = xy(self.pop_number()?)?;

                    let y = xy(self.pop_number()?)?;
                    let x = xy(self.pop_number()?)?;

                    let control = id(self.pop_number()?)?;

                    self.gui.canvas_line(control, x, y, x2, y2, c, width)?;
                }

                GuiCanvasRect | GuiCanvasEllipse => {
                    let filled = boolean(self.pop()?)?;

                    let c = rgb(self.pop_number()?)?;

                    let h = int(self.pop_number()?, 1, 32767)?;

                    let w = int(self.pop_number()?, 1, 32767)?;

                    let y = xy(self.pop_number()?)?;
                    let x = xy(self.pop_number()?)?;

                    let control = id(self.pop_number()?)?;

                    self.gui.canvas_shape(
                        control,
                        x,
                        y,
                        w,
                        h,
                        c,
                        filled,
                        opcode == GuiCanvasEllipse,
                    )?;
                }

                GuiCanvasText => {
                    let c = rgb(self.pop_number()?)?;

                    let text = self.pop_text()?;

                    let y = xy(self.pop_number()?)?;
                    let x = xy(self.pop_number()?)?;

                    let control = id(self.pop_number()?)?;

                    self.gui.canvas_text(control, x, y, &text, c)?;
                }

                GuiSplitterBind => {
                    let max = int(self.pop_number()?, 1, 8192)?;

                    let min = int(self.pop_number()?, 1, 8192)?;

                    let target = id(self.pop_number()?)?;

                    let splitter = id(self.pop_number()?)?;

                    self.gui.bind_splitter(splitter, target, min, max)?;
                }

                GuiControlFont => {
                    let underline = boolean(self.pop()?)?;

                    let italic = boolean(self.pop()?)?;

                    let bold = boolean(self.pop()?)?;

                    let size = int(self.pop_number()?, 1, 200)?;

                    let face = self.pop_text()?;

                    let control = id(self.pop_number()?)?;

                    self.gui
                        .control_font(control, &face, size, bold, italic, underline)?;
                }

                _ => {
                    return Err("Invalid designer opcode".into());
                }
            }

            Ok(VmStatus::Running)
        }
    }
}
