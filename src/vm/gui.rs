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
                let height = window_dimension(self.pop_number()?)?;
                let width = window_dimension(self.pop_number()?)?;
                let title = self.pop_text()?;

                if self.graphics.is_some() {
                    return Err("Cannot open GUI while SCREEN is active".into());
                }

                self.gui.open(&title, width, height)?;
            }

            GuiRun => {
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

            _ => {
                unreachable!("Invalid GUI opcode");
            }
        }

        Ok(VmStatus::Running)
    }
}
