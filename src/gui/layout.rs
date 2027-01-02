use super::{controls::ControlKind, native::GuiRuntime};

use std::{collections::BTreeMap, mem::zeroed, ptr::null_mut};

use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::ScreenToClient,
    UI::{
        Input::KeyboardAndMouse::{EnableWindow, GetFocus, IsWindowEnabled, SetFocus},
        WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bounds {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dock {
    Left,
    Top,
    Right,
    Bottom,
    Fill,
}

#[derive(Clone, Copy)]
enum Rule {
    Anchor {
        base: Bounds,
        parent: (i32, i32),
        flags: u8,
    },

    Dock {
        side: Dock,
        extent: i32,
    },
}

#[derive(Default)]
pub(super) struct LayoutState {
    rules: BTreeMap<u16, Rule>,
    pub(super) last_size: Option<(i32, i32)>,
}

const LEFT: u8 = 1;
const TOP: u8 = 2;
const RIGHT: u8 = 4;
const BOTTOM: u8 = 8;

// Anchor 문자열 분석
fn parse_anchor(name: &str) -> Result<u8, String> {
    if name.trim().eq_ignore_ascii_case("None") {
        return Ok(0);
    }

    let mut flags = 0;

    for part in name.split(',') {
        flags |= match part.trim().to_ascii_uppercase().as_str() {
            "LEFT" => LEFT,
            "TOP" => TOP,
            "RIGHT" => RIGHT,
            "BOTTOM" => BOTTOM,

            _ => {
                return Err(format!("Invalid anchor: {part}"));
            }
        };
    }

    Ok(flags)
}

// 한 방향의 Anchor 위치 계산
fn anchor_axis(pos: i32, size: i32, delta: i32, start: bool, end: bool) -> (i32, i32) {
    match (start, end) {
        (true, true) => (pos, (size + delta).max(1)),

        (true, false) => (pos, size),

        (false, true) => (pos + delta, size),

        (false, false) => (pos + delta / 2, size),
    }
}

// Dock 영역 계산
fn dock_bounds(space: &mut Bounds, side: Dock, extent: i32) -> Bounds {
    let mut r = *space;

    match side {
        Dock::Left => {
            r.w = extent.min(space.w);

            space.x += r.w;
            space.w -= r.w;
        }

        Dock::Right => {
            r.w = extent.min(space.w);

            r.x += space.w - r.w;
            space.w -= r.w;
        }

        Dock::Top => {
            r.h = extent.min(space.h);

            space.y += r.h;
            space.h -= r.h;
        }

        Dock::Bottom => {
            r.h = extent.min(space.h);

            r.y += space.h - r.h;
            space.h -= r.h;
        }

        Dock::Fill => {}
    }

    r
}

impl GuiRuntime {
    // Form 내부 크기
    pub(crate) fn client_size(&mut self) -> Result<(i32, i32), String> {
        if !self.is_open() {
            return Err("GUI window is not open".into());
        }

        let hwnd = self.hwnd.ok_or("Missing window")?;

        let mut rect: RECT = unsafe { zeroed() };

        if (unsafe { GetClientRect(hwnd, &mut rect) }) == 0 {
            return Err("Cannot read client size".into());
        }

        Ok((rect.right - rect.left, rect.bottom - rect.top))
    }

    // Control 위치 및 크기
    pub(crate) fn control_bounds(&mut self, id: u16) -> Result<Bounds, String> {
        let control = self.get_control(id)?;

        let parent = self.container_hwnd(control.parent)?;

        let mut rect: RECT = unsafe { zeroed() };

        if (unsafe { GetWindowRect(control.hwnd, &mut rect) }) == 0 {
            return Err("Cannot read control bounds".into());
        }

        let mut point = POINT {
            x: rect.left,
            y: rect.top,
        };

        if (unsafe { ScreenToClient(parent, &mut point) }) == 0 {
            return Err("Cannot convert control coordinates".into());
        }

        let mut h = rect.bottom - rect.top;

        // ComboBox 드롭다운 높이 보존
        if control.kind == ControlKind::ComboBox {
            let mut drop_rect: RECT = unsafe { zeroed() };

            let result = unsafe {
                SendMessageW(
                    control.hwnd,
                    CB_GETDROPPEDCONTROLRECT,
                    0,
                    &mut drop_rect as *mut _ as isize,
                )
            };

            if result != 0 {
                h = h.max(drop_rect.bottom - drop_rect.top);
            }
        }

        Ok(Bounds {
            x: point.x,
            y: point.y,
            w: rect.right - rect.left,
            h,
        })
    }

    // 내부 Control 배치
    fn place(&mut self, id: u16, r: Bounds) -> Result<(), String> {
        let control = self.get_control(id)?;

        let result = unsafe {
            SetWindowPos(
                control.hwnd,
                null_mut(),
                r.x,
                r.y,
                r.w.max(1),
                r.h.max(1),
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };

        if result == 0 {
            return Err("Cannot move control".into());
        }

        Ok(())
    }

    // 수동 위치 및 크기 변경
    pub(crate) fn move_control(&mut self, id: u16, r: Bounds) -> Result<(), String> {
        self.place(id, r)?;

        self.layout.rules.remove(&id);

        self.apply_layout()
    }

    // Anchor 설정
    pub(crate) fn set_anchor(&mut self, id: u16, name: &str) -> Result<(), String> {
        let flags = parse_anchor(name)?;
        let base = self.control_bounds(id)?;

        let parent_id = self.get_control(id)?.parent;
        let parent = self.container_size(parent_id)?;

        self.layout.rules.insert(
            id,
            Rule::Anchor {
                base,
                parent,
                flags,
            },
        );

        self.apply_layout()
    }

    // Dock 설정
    pub(crate) fn set_dock(&mut self, id: u16, name: &str) -> Result<(), String> {
        let side = match name.trim().to_ascii_uppercase().as_str() {
            "LEFT" => Dock::Left,
            "TOP" => Dock::Top,
            "RIGHT" => Dock::Right,
            "BOTTOM" => Dock::Bottom,
            "FILL" => Dock::Fill,

            "NONE" => {
                self.get_control(id)?;

                self.layout.rules.remove(&id);

                return self.apply_layout();
            }

            _ => {
                return Err("Invalid Dock mode".into());
            }
        };

        let r = self.control_bounds(id)?;

        // Fill은 창마다 하나만 허용
        let parent_id = self.get_control(id)?.parent;

        if side == Dock::Fill
            && self.layout.rules.iter().any(|(&other, rule)| {
                other != id
                    && self
                        .controls
                        .get(&other)
                        .is_some_and(|c| c.parent == parent_id)
                    && matches!(
                        rule,
                        Rule::Dock {
                            side: Dock::Fill,
                            ..
                        }
                    )
            })
        {
            return Err("Only one Fill control per container".into());
        }

        let extent = if matches!(side, Dock::Left | Dock::Right) {
            r.w
        } else {
            r.h
        };

        self.layout.rules.insert(id, Rule::Dock { side, extent });

        self.apply_layout()
    }

    // 전체 레이아웃 계산
    pub(crate) fn apply_layout(&mut self) -> Result<(), String> {
        let (w, h) = self.client_size()?;

        let hwnd = self.hwnd.ok_or("Missing window")?;

        if w <= 0 || h <= 0 || (unsafe { IsIconic(hwnd) }) != 0 {
            return Ok(());
        }

        self.layout_container(0)
    }

    // Form 크기 변경 감지
    pub(crate) fn sync_layout(&mut self) -> Result<(), String> {
        if !self.is_open() {
            return Ok(());
        }

        let hwnd = self.hwnd.ok_or("Missing window")?;

        if (unsafe { IsIconic(hwnd) }) != 0 {
            return Ok(());
        }

        let size = self.client_size()?;

        if size.0 <= 0 || size.1 <= 0 {
            return Ok(());
        }

        if self.layout.last_size != Some(size) {
            self.apply_layout()?;

            let previous = self.layout.last_size.replace(size);

            if previous.is_some() {
                self.queue_form_resize();
            }
        }

        Ok(())
    }

    // Enabled 설정
    pub(crate) fn set_control_enabled(&mut self, id: u16, enabled: bool) -> Result<(), String> {
        let hwnd = self.get_control(id)?.hwnd;

        unsafe {
            EnableWindow(hwnd, if enabled { 1 } else { 0 });
        }

        Ok(())
    }

    pub(crate) fn control_enabled(&mut self, id: u16) -> Result<bool, String> {
        let hwnd = self.get_control(id)?.hwnd;

        Ok((unsafe { IsWindowEnabled(hwnd) }) != 0)
    }

    // Visible 설정
    pub(crate) fn set_control_visible(&mut self, id: u16, visible: bool) -> Result<(), String> {
        let hwnd = self.get_control(id)?.hwnd;

        unsafe {
            ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }

        Ok(())
    }

    pub(crate) fn control_visible(&mut self, id: u16) -> Result<bool, String> {
        let hwnd = self.get_control(id)?.hwnd;

        Ok((unsafe { IsWindowVisible(hwnd) }) != 0)
    }

    // Focus 설정
    pub(crate) fn focus_control(&mut self, id: u16) -> Result<bool, String> {
        let hwnd = self.get_control(id)?.hwnd;

        unsafe {
            SetFocus(hwnd);
        }

        Ok((unsafe { GetFocus() }) == hwnd)
    }

    pub(super) fn forget_layout(&mut self, id: u16) {
        self.layout.rules.remove(&id);
    }

    fn layout_container(&mut self, parent_id: u16) -> Result<(), String> {
        let (w, h) = self.container_size(parent_id)?;

        let rules: Vec<_> = self
            .layout
            .rules
            .iter()
            .filter(|(id, _)| {
                self.controls
                    .get(*id)
                    .is_some_and(|c| c.parent == parent_id)
            })
            .map(|(&id, &rule)| (id, rule))
            .collect();

        let mut space =
            if parent_id != 0 && self.get_control(parent_id)?.kind == ControlKind::GroupBox {
                Bounds {
                    x: 8,
                    y: 22,
                    w: (w - 16).max(0),
                    h: (h - 30).max(0),
                }
            } else {
                Bounds { x: 0, y: 0, w, h }
            };

        let mut fill = None;

        for (id, rule) in rules {
            match rule {
                Rule::Dock {
                    side: Dock::Fill, ..
                } => {
                    fill = Some(id);
                }

                Rule::Dock { side, extent } => {
                    let r = dock_bounds(&mut space, side, extent);

                    self.place(id, r)?;
                }

                Rule::Anchor {
                    base,
                    parent,
                    flags,
                } => {
                    let (x, cw) = anchor_axis(
                        base.x,
                        base.w,
                        w - parent.0,
                        (flags & LEFT) != 0,
                        (flags & RIGHT) != 0,
                    );

                    let (y, ch) = anchor_axis(
                        base.y,
                        base.h,
                        h - parent.1,
                        (flags & TOP) != 0,
                        (flags & BOTTOM) != 0,
                    );

                    self.place(id, Bounds { x, y, w: cw, h: ch })?;
                }
            }
        }

        if let Some(id) = fill {
            self.place(id, space)?;
        }

        let children: Vec<_> = self
            .controls
            .iter()
            .filter(|(_, c)| {
                c.parent == parent_id
                    && matches!(c.kind, ControlKind::Panel | ControlKind::GroupBox)
            })
            .map(|(&id, _)| id)
            .collect();

        for child in children {
            self.layout_container(child)?;
        }

        Ok(())
    }

    pub(super) fn splitter_dock_info(&self, id: u16) -> Result<(bool, i32, i32), String> {
        match self.layout.rules.get(&id).copied() {
            Some(Rule::Dock { side, extent }) => match side {
                Dock::Left => Ok((true, 1, extent)),

                Dock::Right => Ok((true, -1, extent)),

                Dock::Top => Ok((false, 1, extent)),

                Dock::Bottom => Ok((false, -1, extent)),

                Dock::Fill => Err("Splitter cannot resize Fill".into()),
            },

            _ => Err("Splitter target must be docked".into()),
        }
    }

    pub(super) fn set_dock_extent(&mut self, id: u16, extent: i32) -> Result<(), String> {
        let Some(Rule::Dock {
            extent: current, ..
        }) = self.layout.rules.get_mut(&id)
        else {
            return Err("Splitter target must be docked".into());
        };

        *current = extent;

        self.apply_layout()
    }
}
