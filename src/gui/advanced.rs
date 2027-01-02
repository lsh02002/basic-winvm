use super::{
    controls::{Control, ControlKind},
    native::GuiRuntime,
};

use std::{
    collections::HashMap,
    mem::{size_of, zeroed},
};

use windows_sys::Win32::UI::{
    Controls::*,
    WindowsAndMessaging::{
        SendMessageW, SetWindowPos, ShowWindow, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SW_HIDE, SW_SHOW,
    },
};

#[derive(Default)]
pub(super) struct AdvancedState {
    // DataGrid ID -> Column Count
    columns: HashMap<u16, i32>,

    // (TreeView ID, Node ID) -> Native Node
    nodes: HashMap<(u16, u16), isize>,

    // Control ID -> (Tab ID, Page Index)
    tab_pages: HashMap<u16, (u16, i32)>,
}

fn wide(text: &str) -> Result<Vec<u16>, String> {
    if text.contains('\0') {
        return Err("Invalid control text".into());
    }

    let mut result: Vec<u16> = text.encode_utf16().collect();

    if result.len() > 4095 {
        return Err("Control text is too long".into());
    }

    result.push(0);

    Ok(result)
}

pub(super) fn init_advanced() -> Result<(), String> {
    let config = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,

        dwICC: ICC_LISTVIEW_CLASSES | ICC_TREEVIEW_CLASSES | ICC_TAB_CLASSES,
    };

    if (unsafe { InitCommonControlsEx(&config) }) == 0 {
        return Err("Cannot initialize advanced controls".into());
    }

    Ok(())
}

impl GuiRuntime {
    fn typed_control(&mut self, id: u16, kind: ControlKind) -> Result<Control, String> {
        let control = self.get_control(id)?;

        if control.kind != kind {
            return Err("Invalid control type".into());
        }

        Ok(control)
    }

    pub(crate) fn grid_add_column(
        &mut self,
        id: u16,
        text: &str,
        width: i32,
    ) -> Result<(), String> {
        let control = self.typed_control(id, ControlKind::DataGrid)?;

        let index = self.advanced.columns.get(&id).copied().unwrap_or(0);

        if index >= 128 {
            return Err("Too many DataGrid columns".into());
        }

        let mut text = wide(text)?;
        let mut column: LVCOLUMNW = unsafe { zeroed() };

        column.mask = LVCF_TEXT | LVCF_WIDTH;
        column.cx = width;
        column.pszText = text.as_mut_ptr();

        let result = unsafe {
            SendMessageW(
                control.hwnd,
                LVM_INSERTCOLUMNW,
                index as usize,
                &column as *const _ as isize,
            )
        };

        if result < 0 {
            return Err("Cannot insert DataGrid column".into());
        }

        self.advanced.columns.insert(id, index + 1);

        Ok(())
    }

    pub(crate) fn grid_row_count(&mut self, id: u16) -> Result<i32, String> {
        let control = self.typed_control(id, ControlKind::DataGrid)?;
        let count = unsafe { SendMessageW(control.hwnd, LVM_GETITEMCOUNT, 0, 0) };

        Ok(count as i32)
    }

    pub(crate) fn grid_add_row(&mut self, id: u16, text: &str) -> Result<(), String> {
        let control = self.typed_control(id, ControlKind::DataGrid)?;
        let columns = self.advanced.columns.get(&id).copied().unwrap_or(0);

        if columns == 0 {
            return Err("Create DataGrid columns first".into());
        }

        let row = self.grid_row_count(id)?;

        if row >= 32767 {
            return Err("Too many DataGrid rows".into());
        }

        let mut text = wide(text)?;
        let mut item: LVITEMW = unsafe { zeroed() };

        item.mask = LVIF_TEXT;
        item.iItem = row;
        item.iSubItem = 0;
        item.pszText = text.as_mut_ptr();

        let result =
            unsafe { SendMessageW(control.hwnd, LVM_INSERTITEMW, 0, &item as *const _ as isize) };

        if result < 0 {
            return Err("Cannot insert DataGrid row".into());
        }

        Ok(())
    }

    fn validate_cell(&mut self, id: u16, row: i32, column: i32) -> Result<(), String> {
        let rows = self.grid_row_count(id)?;
        let columns = self.advanced.columns.get(&id).copied().unwrap_or(0);

        if row < 0 || row >= rows || column < 0 || column >= columns {
            return Err("DataGrid cell out of range".into());
        }

        Ok(())
    }

    pub(crate) fn grid_set_cell(
        &mut self,
        id: u16,
        row: i32,
        column: i32,
        text: &str,
    ) -> Result<(), String> {
        self.validate_cell(id, row, column)?;

        let control = self.typed_control(id, ControlKind::DataGrid)?;
        let mut text = wide(text)?;
        let mut item: LVITEMW = unsafe { zeroed() };

        item.mask = LVIF_TEXT;
        item.iItem = row;
        item.iSubItem = column;
        item.pszText = text.as_mut_ptr();

        let result = unsafe {
            SendMessageW(
                control.hwnd,
                LVM_SETITEMTEXTW,
                row as usize,
                &item as *const _ as isize,
            )
        };

        if result == 0 {
            return Err("Cannot update DataGrid cell".into());
        }

        Ok(())
    }

    pub(crate) fn grid_get_cell(
        &mut self,
        id: u16,
        row: i32,
        column: i32,
    ) -> Result<String, String> {
        self.validate_cell(id, row, column)?;

        let control = self.typed_control(id, ControlKind::DataGrid)?;

        let mut buffer = vec![0u16; 4096];

        let mut item: LVITEMW = unsafe { zeroed() };

        item.iSubItem = column;
        item.pszText = buffer.as_mut_ptr();
        item.cchTextMax = buffer.len() as i32;

        let copied = unsafe {
            SendMessageW(
                control.hwnd,
                LVM_GETITEMTEXTW,
                row as usize,
                &mut item as *mut _ as isize,
            )
        };

        if copied < 0 || (copied as usize) >= buffer.len() {
            return Err("Cannot read DataGrid cell".into());
        }

        Ok(String::from_utf16_lossy(&buffer[..copied as usize]))
    }

    pub(crate) fn grid_selected_row(&mut self, id: u16) -> Result<i32, String> {
        let control = self.typed_control(id, ControlKind::DataGrid)?;

        let row = unsafe {
            SendMessageW(
                control.hwnd,
                LVM_GETNEXTITEM,
                usize::MAX,
                LVNI_SELECTED as isize,
            )
        };

        Ok(row as i32)
    }

    pub(crate) fn grid_clear(&mut self, id: u16) -> Result<(), String> {
        let control = self.typed_control(id, ControlKind::DataGrid)?;
        let result = unsafe { SendMessageW(control.hwnd, LVM_DELETEALLITEMS, 0, 0) };
        if result == 0 {
            return Err("Cannot clear DataGrid".into());
        }

        Ok(())
    }

    pub(crate) fn tree_add_node(
        &mut self,
        id: u16,
        node_id: u16,
        parent_id: u16,
        text: &str,
    ) -> Result<(), String> {
        let control = self.typed_control(id, ControlKind::TreeView)?;

        if node_id == 0 {
            return Err("Invalid tree node ID".into());
        }

        if self.advanced.nodes.contains_key(&(id, node_id)) {
            return Err("Duplicate tree node ID".into());
        }

        let parent = if parent_id == 0 {
            TVI_ROOT as isize
        } else {
            self.advanced
                .nodes
                .get(&(id, parent_id))
                .copied()
                .ok_or("Unknown parent node")?
        };

        let mut text = wide(text)?;
        let mut item: TVITEMW = unsafe { zeroed() };

        item.mask = TVIF_TEXT | TVIF_PARAM;
        item.pszText = text.as_mut_ptr();
        item.lParam = node_id as isize;

        let mut insert: TVINSERTSTRUCTW = unsafe { zeroed() };

        insert.hParent = parent as _;
        insert.hInsertAfter = TVI_LAST;
        insert.Anonymous.item = item;

        let node = unsafe {
            SendMessageW(
                control.hwnd,
                TVM_INSERTITEMW,
                0,
                &insert as *const _ as isize,
            )
        };

        if node == 0 {
            return Err("Cannot insert TreeView node".into());
        }

        self.advanced.nodes.insert((id, node_id), node);

        if parent_id != 0 {
            unsafe {
                SendMessageW(control.hwnd, TVM_EXPAND, TVE_EXPAND as usize, parent);
            }
        }

        Ok(())
    }

    pub(crate) fn tree_selected_node(&mut self, id: u16) -> Result<i32, String> {
        let control = self.typed_control(id, ControlKind::TreeView)?;

        let selected =
            unsafe { SendMessageW(control.hwnd, TVM_GETNEXTITEM, TVGN_CARET as usize, 0) };

        if selected == 0 {
            return Ok(-1);
        }

        let mut item: TVITEMW = unsafe { zeroed() };

        item.mask = TVIF_PARAM;
        item.hItem = selected as _;

        let result =
            unsafe { SendMessageW(control.hwnd, TVM_GETITEMW, 0, &mut item as *mut _ as isize) };

        if result == 0 {
            return Err("Cannot read TreeView node".into());
        }

        Ok(item.lParam as i32)
    }

    pub(crate) fn tab_add(&mut self, id: u16, text: &str) -> Result<(), String> {
        let control = self.typed_control(id, ControlKind::TabControl)?;

        let count = unsafe { SendMessageW(control.hwnd, TCM_GETITEMCOUNT, 0, 0) };

        if count < 0 || count >= 256 {
            return Err("Too many tab pages".into());
        }

        let mut text = wide(text)?;
        let mut item: TCITEMW = unsafe { zeroed() };

        item.mask = TCIF_TEXT;
        item.pszText = text.as_mut_ptr();

        let result = unsafe {
            SendMessageW(
                control.hwnd,
                TCM_INSERTITEMW,
                count as usize,
                &item as *const _ as isize,
            )
        };

        if result < 0 {
            return Err("Cannot add Tab page".into());
        }

        Ok(())
    }

    fn validate_tab(&mut self, id: u16, index: i32) -> Result<(), String> {
        let control = self.typed_control(id, ControlKind::TabControl)?;
        let count = unsafe { SendMessageW(control.hwnd, TCM_GETITEMCOUNT, 0, 0) };

        if index < 0 || (index as isize) >= count {
            return Err("Tab index out of range".into());
        }

        Ok(())
    }

    pub(crate) fn tab_selected_index(&mut self, id: u16) -> Result<i32, String> {
        let control = self.typed_control(id, ControlKind::TabControl)?;
        let result = unsafe { SendMessageW(control.hwnd, TCM_GETCURSEL, 0, 0) };

        Ok(result as i32)
    }

    pub(crate) fn tab_select(&mut self, id: u16, index: i32) -> Result<(), String> {
        self.validate_tab(id, index)?;

        let control = self.typed_control(id, ControlKind::TabControl)?;

        unsafe {
            SendMessageW(control.hwnd, TCM_SETCURSEL, index as usize, 0);
        }

        self.refresh_tab(id)
    }

    pub(crate) fn tab_attach(
        &mut self,
        tab_id: u16,
        index: i32,
        control_id: u16,
    ) -> Result<(), String> {
        self.validate_tab(tab_id, index)?;

        let control = self.get_control(control_id)?;

        if control.kind == ControlKind::TabControl
            || control.parent != self.get_control(tab_id)?.parent
        {
            return Err("Tab and attached control must share a parent; no nested tabs".into());
        }

        let result = unsafe {
            SetWindowPos(
                control.hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };

        if result == 0 {
            return Err("Cannot position tab control".into());
        }

        self.advanced.tab_pages.insert(control_id, (tab_id, index));
        self.refresh_tab(tab_id)
    }

    pub(super) fn refresh_tab(&mut self, tab_id: u16) -> Result<(), String> {
        let selected = self.tab_selected_index(tab_id)?;

        for (&control_id, &(owner, page)) in &self.advanced.tab_pages {
            if owner != tab_id {
                continue;
            }

            let Some(control) = self.controls.get(&control_id) else {
                continue;
            };

            unsafe {
                ShowWindow(
                    control.hwnd,
                    if page == selected { SW_SHOW } else { SW_HIDE },
                );
            }
        }

        Ok(())
    }

    pub(super) fn forget_advanced_control(&mut self, id: u16) {
        self.advanced.columns.remove(&id);

        self.advanced.nodes.retain(|&(owner, _), _| owner != id);

        for (&child, &(tab, _)) in &self.advanced.tab_pages {
            if tab == id {
                if let Some(c) = self.controls.get(&child) {
                    unsafe {
                        ShowWindow(c.hwnd, SW_SHOW);
                    }
                }
            }
        }

        self.advanced
            .tab_pages
            .retain(|&child, (tab, _)| child != id && *tab != id);
    }
}

impl GuiRuntime {
    pub(crate) fn grid_load_data(
        &mut self,
        id: u16,
        columns: &[String],
        rows: &[Vec<String>],
    ) -> Result<(), String> {
        let control = self.typed_control(id, ControlKind::DataGrid)?;

        if columns.is_empty() || columns.len() > 128 {
            return Err("Invalid DataGrid columns".into());
        }

        if rows.len() > 32767 {
            return Err("Too many DataGrid rows".into());
        }

        // 기존 DataGrid를 변경하기 전에 검사
        for column in columns {
            wide(column)?;
        }

        for row in rows {
            if row.len() != columns.len() {
                return Err("Invalid DataGrid row".into());
            }

            for cell in row {
                wide(cell)?;
            }
        }

        // 기존 행 제거
        self.grid_clear(id)?;

        // 기존 열 제거
        let mut count = self.advanced.columns.get(&id).copied().unwrap_or(0);

        while count > 0 {
            let result =
                unsafe { SendMessageW(control.hwnd, LVM_DELETECOLUMN, (count - 1) as usize, 0) };

            if result == 0 {
                return Err("Cannot remove DataGrid column".into());
            }

            count -= 1;

            self.advanced.columns.insert(id, count);
        }

        // SQL 결과의 컬럼명 추가
        for column in columns {
            self.grid_add_column(id, column, 140)?;
        }

        // SQL 결과의 행 추가
        for (row_index, row) in rows.iter().enumerate() {
            self.grid_add_row(id, &row[0])?;

            for (column_index, text) in row.iter().enumerate().skip(1) {
                self.grid_set_cell(id, row_index as i32, column_index as i32, text)?;
            }
        }

        Ok(())
    }

    pub(crate) fn tab_reset(&mut self, id: u16) -> Result<(), String> {
        let control = self.typed_control(id, ControlKind::TabControl)?;

        if self
            .advanced
            .tab_pages
            .values()
            .any(|&(owner, _)| owner == id)
        {
            return Err("Cannot reset a tab with attached controls".into());
        }

        let result = unsafe { SendMessageW(control.hwnd, TCM_DELETEALLITEMS, 0, 0) };

        if result == 0 {
            let count = unsafe { SendMessageW(control.hwnd, TCM_GETITEMCOUNT, 0, 0) };

            if count != 0 {
                return Err("Cannot reset tabs".into());
            }
        }

        Ok(())
    }
}
