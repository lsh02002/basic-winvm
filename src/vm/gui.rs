use super::{ Op, Value, Vm, VmStatus };

fn window_dimension(number: f64) -> Result<i32, String> {
    if !number.is_finite() || number.fract() != 0.0 || !(100.0..=8192.0).contains(&number) {
        return Err("Window dimension must be an integer from 100 to 8192".into());
    }

    Ok(number as i32)
}

impl Vm {
    pub(super) fn execute_gui(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;

        if self.active_task != 0 {
            return Err("GUI operations must run in the main task".into());
        }

        match opcode {
            GuiOpen => {
                #[cfg(windows)]
                if self.in_gui_callback() {
                    return Err("GUIOPEN cannot be called inside a GUI callback".into());
                }

                let height = window_dimension(self.pop_number()?)?;
                let width = window_dimension(self.pop_number()?)?;
                let title = self.pop_text()?;

                if self.graphics.is_some() {
                    return Err("Cannot open GUI while SCREEN is active".into());
                }

                self.gui.open(&title, width, height)?;

                #[cfg(windows)]
                self.gui_handlers.clear();
            }

            GuiRun => {
                #[cfg(windows)]
                self.run_gui_events()?;

                #[cfg(not(windows))]
                self.gui.run()?;
            }

            GuiClose => {
                self.gui.close()?;
            }

            GuiPoll => {
                self.gui.poll()?;
            }

            GuiIsOpen => {
                let open = self.gui.is_open();

                self.stack.push(Value::Boolean(open));
            }

            | GuiAddControl
            | GuiSetText
            | GuiGetText
            | GuiSetChecked
            | GuiIsChecked
            | GuiAddItem
            | GuiSelectItem
            | GuiSelectedIndex => {
                self.execute_gui_control(opcode)?;
            }
            GuiAddHandler | GuiRemoveHandler => {
                #[cfg(windows)]
                self.execute_gui_handler(opcode)?;

                #[cfg(not(windows))]
                return Err("GUI events require Windows".into());
            }
            | GuiSetProgress
            | GuiGetProgress
            | GuiAddMenuItem
            | GuiStartTimer
            | GuiStopTimer
            | GuiMessageBox => {
                self.execute_gui_extended(opcode)?;
            }

            _ => {
                unreachable!("Invalid GUI opcode");
            }
        }

        Ok(VmStatus::Running)
    }
}

#[cfg(windows)]
fn control_integer(number: f64, min: i32, max: i32) -> Result<i32, String> {
    if
        !number.is_finite() ||
        number.fract() != 0.0 ||
        number < (min as f64) ||
        number > (max as f64)
    {
        return Err(format!("Control value must be an integer from {min} to {max}"));
    }

    Ok(number as i32)
}

#[cfg(windows)]
fn control_id(number: f64) -> Result<u16, String> {
    Ok(control_integer(number, 1, 32767)? as u16)
}

impl Vm {
    #[cfg(windows)]
    fn execute_gui_control(&mut self, opcode: Op) -> Result<(), String> {
        use Op::*;

        match opcode {
            GuiAddControl => {
                let height = control_integer(self.pop_number()?, 1, 8192)?;

                let width = control_integer(self.pop_number()?, 1, 8192)?;

                let y = control_integer(self.pop_number()?, 0, 8192)?;

                let x = control_integer(self.pop_number()?, 0, 8192)?;

                let text = self.pop_text()?;

                let id = control_id(self.pop_number()?)?;

                let kind = self.pop_text()?;

                self.gui.add_control(&kind, id, &text, x, y, width, height)?;
            }

            GuiSetText => {
                let text = self.pop_text()?;

                let id = control_id(self.pop_number()?)?;

                self.gui.set_text(id, &text)?;
            }

            GuiGetText => {
                let id = control_id(self.pop_number()?)?;

                let text = self.gui.get_text(id)?;

                self.stack.push(Value::Text(text));
            }

            GuiSetChecked => {
                let checked = match self.pop()? {
                    Value::Boolean(value) => value,

                    _ => {
                        return Err("Expected Boolean".into());
                    }
                };

                let id = control_id(self.pop_number()?)?;

                self.gui.set_checked(id, checked)?;
            }

            GuiIsChecked => {
                let id = control_id(self.pop_number()?)?;

                let checked = self.gui.is_checked(id)?;

                self.stack.push(Value::Boolean(checked));
            }

            GuiAddItem => {
                let text = self.pop_text()?;

                let id = control_id(self.pop_number()?)?;

                self.gui.add_item(id, &text)?;
            }

            GuiSelectItem => {
                let index = control_integer(self.pop_number()?, -1, 32767)?;

                let id = control_id(self.pop_number()?)?;

                self.gui.select_item(id, index)?;
            }

            GuiSelectedIndex => {
                let id = control_id(self.pop_number()?)?;

                let index = self.gui.selected_index(id)?;

                self.stack.push(Value::Number(index as f64));
            }

            _ => {
                unreachable!("Invalid GUI control opcode");
            }
        }

        Ok(())
    }

    #[cfg(not(windows))]
    fn execute_gui_control(&mut self, _opcode: Op) -> Result<(), String> {
        Err("GUI controls require Windows".into())
    }
}

impl Vm {
    #[cfg(windows)]
    fn execute_gui_extended(&mut self, opcode: Op) -> Result<(), String> {
        use Op::*;

        match opcode {
            GuiSetProgress => {
                let value = control_integer(self.pop_number()?, 0, 100)?;
                let id = control_id(self.pop_number()?)?;

                self.gui.set_progress(id, value)?;
            }

            GuiGetProgress => {
                let id = control_id(self.pop_number()?)?;
                let value = self.gui.get_progress(id)?;

                self.stack.push(Value::Number(value as f64));
            }

            GuiAddMenuItem => {
                let text = self.pop_text()?;
                let group = self.pop_text()?;
                let id = control_id(self.pop_number()?)?;

                self.gui.add_menu_item(id, &group, &text)?;
            }

            GuiStartTimer => {
                let interval = control_integer(self.pop_number()?, 10, 86_400_000)?;
                let id = control_id(self.pop_number()?)?;

                self.gui.start_timer(id, interval as u32)?;
            }

            GuiStopTimer => {
                let id = control_id(self.pop_number()?)?;

                self.gui.stop_timer(id)?;
            }

            GuiMessageBox => {
                let mode = self.pop_text()?;
                let text = self.pop_text()?;
                let title = self.pop_text()?;
                let result = self.gui.message_box(&title, &text, &mode)?;

                self.stack.push(Value::Number(result as f64));
            }

            _ => {
                unreachable!("Invalid extended GUI opcode");
            }
        }

        Ok(())
    }

    #[cfg(not(windows))]
    fn execute_gui_extended(&mut self, _opcode: Op) -> Result<(), String> {
        Err("Extended GUI requires Windows".into())
    }
}
