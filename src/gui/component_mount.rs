use super::native::GuiRuntime;
use crate::components::{actual_id, Layout, Template};

impl GuiRuntime {
    pub(crate) fn mount_component(
        &mut self,
        template: &Template,
        parent: u16,
        base: u16,
        x: i32,
        y: i32,
    ) -> Result<(), String> {
        // Validate all IDs and external parent before any native mutation.
        self.container_hwnd(parent)?;
        for id in template.ids(base)? {
            if self.control_exists(id) {
                return Err(format!("Component control ID already exists: {id}"));
            }
        }

        self.add_child(parent, "Panel", base, "", x, y, template.w, template.h)?;
        let result = (|| {
            self.set_control_visible(base, false)?;
            for p in &template.parts {
                let id = actual_id(base, p.offset)?;
                self.add_child(
                    actual_id(base, p.parent)?,
                    &p.kind,
                    id,
                    &p.text,
                    p.x,
                    p.y,
                    p.w,
                    p.h,
                )?;
                for value in &p.items {
                    if p.kind == "TABCONTROL" {
                        self.tab_add(id, value)?;
                    } else {
                        self.add_item(id, value)?;
                    }
                }
                for (caption, width) in &p.columns {
                    self.grid_add_column(id, caption, *width)?;
                }
                if let Some(value) = p.value {
                    match p.kind.as_str() {
                        "CHECKBOX" | "RADIOBUTTON" => self.set_checked(id, value != 0)?,
                        "PROGRESSBAR" => self.set_progress(id, value)?,
                        "COMBOBOX" | "LISTBOX" => self.select_item(id, value)?,
                        "TABCONTROL" => self.tab_select(id, value)?,
                        "HSCROLLBAR" | "VSCROLLBAR" => self.scroll_set(id, value)?,
                        _ => return Err("Invalid component value".into()),
                    }
                }
                self.set_control_enabled(id, p.enabled)?;
                self.set_control_visible(id, p.visible)?;
            }
            // Record anchors against the original design geometry before
            // docking changes the actual parent sizes.
            for p in &template.parts {
                if let Some(Layout::Anchor(value)) = &p.layout {
                    self.set_anchor(actual_id(base, p.offset)?, value)?;
                }
            }
            for p in &template.parts {
                if let Some(Layout::Dock(value)) = &p.layout {
                    self.set_dock(actual_id(base, p.offset)?, value)?;
                }
            }
            self.apply_layout()?;
            self.set_control_visible(base, true)?;
            Ok::<(), String>(())
        })();
        if let Err(error) = result {
            return match self.remove_control(base) {
                Ok(_) => {
                    let _ = self.apply_layout();
                    Err(error)
                }
                Err(cleanup) => Err(format!("{error}; component cleanup failed: {cleanup}")),
            };
        }
        Ok(())
    }
}
