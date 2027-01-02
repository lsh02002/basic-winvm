use super::{ Op, Vm, VmStatus };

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
fn window_id(n: f64) -> Result<u16, String> {
    Ok(int(n, 0, 32767)? as u16)
}

impl Vm {
    // Modal 창 상태 동기화
    #[cfg(windows)]
    pub(super) fn sync_modal_windows(&mut self) -> Result<(), String> {
        let links: Vec<_> = self.modal_links
            .iter()
            .map(|(&child, &owner)| { (child, owner) })
            .collect();

        for (child, owner) in links {
            let child_open = self.gui_window_mut(child).is_ok_and(|g| g.is_open());

            let owner_open = self.gui_window_mut(owner).is_ok_and(|g| g.is_open());

            if child_open && owner_open {
                continue;
            }

            // 부모 창이 먼저 닫히면
            // Modal 창 역시 종료
            if child_open {
                self.gui_window_mut(child)?.close()?;
            }

            // Modal 종료 후 부모 창 복구
            if owner_open {
                self.gui_window_mut(owner)?.set_form_enabled(true)?;
            }

            self.modal_links.remove(&child);
        }

        Ok(())
    }

    // Modal 상태 설정
    #[cfg(windows)]
    fn start_modal(&mut self, child: u16, owner: u16) -> Result<(), String> {
        self.sync_modal_windows()?;

        if
            child == owner ||
            self.modal_links
                .iter()
                .any(|(&c, &o)| { c == child || o == owner || c == owner || o == child })
        {
            return Err("Nested or duplicate modal forms are not supported".into());
        }

        if
            !self.gui_window_mut(child)?.form_enabled()? ||
            !self.gui_window_mut(owner)?.form_enabled()?
        {
            return Err("Modal forms must be enabled".into());
        }

        // 부모 Form 입력 중지
        self.gui_window_mut(owner)?.set_form_enabled(false)?;

        self.modal_links.insert(child, owner);

        // 기본값: Cancel
        self.modal_results.insert(child, 0);

        self.select_gui_window(child)?;

        let _ = self.gui.focus_window()?;

        Ok(())
    }

    // Modal 창 종료
    #[cfg(windows)]
    fn end_modal(&mut self, child: u16, result: i32) -> Result<(), String> {
        if !self.modal_links.contains_key(&child) {
            return Err("Window is not modal".into());
        }

        self.gui_window_mut(child)?.close()?;

        self.modal_results.insert(child, result);

        self.sync_modal_windows()
    }

    // Extended GUI 명령어 실행
    pub(super) fn execute_extra_gui(&mut self, opcode: Op) -> Result<VmStatus, String> {
        if self.active_task != 0 {
            return Err("GUI operations must run in the main task".into());
        }

        #[cfg(not(windows))]
        {
            let _ = opcode;

            Err("Extra GUI requires Windows".into())
        }

        #[cfg(windows)]
        {
            use Op::*;

            match opcode {
                GuiToolbarAddButton | GuiContextAddItem => {
                    let text = self.pop_text()?;

                    let item = id(self.pop_number()?)?;

                    let control = id(self.pop_number()?)?;

                    if opcode == GuiToolbarAddButton {
                        self.gui.toolbar_add_button(control, item, &text)?;
                    } else {
                        self.gui.context_add(control, item, &text)?;
                    }
                }

                GuiToolbarSetEnabled => {
                    let Value::Boolean(enabled) = self.pop()? else {
                        return Err("Expected Boolean".into());
                    };

                    let button = id(self.pop_number()?)?;

                    let toolbar = id(self.pop_number()?)?;

                    self.gui.toolbar_enable(toolbar, button, enabled)?;
                }

                GuiStatusParts | GuiDateSet | GuiDateSetFormat | GuiImageLoad => {
                    let text = self.pop_text()?;

                    let control = id(self.pop_number()?)?;

                    match opcode {
                        GuiStatusParts => {
                            self.gui.status_parts(control, &text)?;
                        }

                        GuiDateSet => {
                            self.gui.date_set(control, &text)?;
                        }

                        GuiDateSetFormat => {
                            self.gui.date_format(control, &text)?;
                        }

                        _ => {
                            self.gui.image_load(control, &text)?;
                        }
                    }
                }

                GuiStatusSetText => {
                    let text = self.pop_text()?;

                    let part = int(self.pop_number()?, 0, 63)? as usize;

                    let control = id(self.pop_number()?)?;

                    self.gui.status_set(control, part, &text)?;
                }

                GuiStatusGetText => {
                    let part = int(self.pop_number()?, 0, 63)? as usize;

                    let control = id(self.pop_number()?)?;

                    let text = self.gui.status_get(control, part)?;

                    self.stack.push(Value::Text(text));
                }

                GuiDateGet => {
                    let control = id(self.pop_number()?)?;

                    let text = self.gui.date_get(control)?;

                    self.stack.push(Value::Text(text));
                }

                GuiContextClear | GuiImageClear => {
                    let control = id(self.pop_number()?)?;

                    if opcode == GuiContextClear {
                        self.gui.context_clear(control)?;
                    } else {
                        self.gui.image_clear(control)?;
                    }
                }

                GuiContextShow => {
                    let menu = id(self.pop_number()?)?;

                    let selected = self.gui.context_show(menu)?;

                    self.stack.push(Value::Number(selected as f64));
                }

                GuiWindowModal => {
                    let owner = window_id(self.pop_number()?)?;

                    let child = window_id(self.pop_number()?)?;

                    self.start_modal(child, owner)?;
                }

                GuiWindowEndModal => {
                    let result = int(self.pop_number()?, 0, 32767)?;

                    let child = window_id(self.pop_number()?)?;

                    self.end_modal(child, result)?;
                }

                GuiWindowModalResult => {
                    let child = window_id(self.pop_number()?)?;

                    self.sync_modal_windows()?;

                    if self.modal_links.contains_key(&child) {
                        return Err("Modal form is still open".into());
                    }

                    let result = *self.modal_results.get(&child).ok_or("No modal result")?;

                    self.stack.push(Value::Number(result as f64));
                }

                _ => unreachable!("Invalid extra GUI opcode"),
            }

            Ok(VmStatus::Running)
        }
    }
}
