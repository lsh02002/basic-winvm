use super::{controls::ControlKind, gui_events::GuiEventKind, native::GuiRuntime};

use std::{
    cell::RefCell,
    collections::HashMap,
    mem::zeroed,
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::{
        Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, SetFocus},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy)]
pub(crate) struct InputData {
    pub(crate) x: i32,
    pub(crate) y: i32,

    pub(crate) screen_x: i32,
    pub(crate) screen_y: i32,

    pub(crate) button: i32,
    pub(crate) buttons: i32,
    pub(crate) key: i32,
}

// Drawing Command
enum Draw {
    Line(i32, i32, i32, i32, u32, i32),

    Shape(i32, i32, i32, i32, u32, bool, bool),

    Text(i32, i32, Vec<u16>, u32),
}

struct Surface {
    background: u32,

    commands: Vec<Draw>,

    splitter: bool,
    horizontal: bool,
}

thread_local! {
    static SURFACES: RefCell<HashMap<HWND, Surface>> = RefCell::new(HashMap::new());
}

fn color(rgb: u32) -> u32 {
    ((rgb & 255) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 255)
}

pub(super) fn attach_surface(hwnd: HWND, splitter: bool) -> Result<(), String> {
    SURFACES.with(|s| {
        s.borrow_mut().insert(
            hwnd,
            Surface {
                background: if splitter { 0xb0b0b0 } else { 0xffffff },

                commands: Vec::new(),
                splitter,
                horizontal: true,
            },
        );
    });

    let result = unsafe { SetWindowSubclass(hwnd, Some(surface_proc), 2, 0) };

    if result == 0 {
        SURFACES.with(|s| {
            s.borrow_mut().remove(&hwnd);
        });

        return Err("Cannot subclass drawing surface".into());
    }

    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }

    Ok(())
}

// Canvas / Splitter Window Procedure
unsafe extern "system" fn surface_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    uid: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);

            return 0;
        }

        WM_ERASEBKGND => {
            return 1;
        }

        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            unsafe {
                SetFocus(hwnd);
                SetCapture(hwnd);
            }

            return 0;
        }

        WM_LBUTTONUP => {
            unsafe {
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
            }

            return 0;
        }

        WM_SETCURSOR => {
            let direction = SURFACES.with(|s| {
                s.borrow()
                    .get(&hwnd)
                    .filter(|s| s.splitter)
                    .map(|s| s.horizontal)
            });

            if let Some(horizontal) = direction {
                unsafe {
                    let cursor =
                        LoadCursorW(null_mut(), if horizontal { IDC_SIZEWE } else { IDC_SIZENS });

                    SetCursor(cursor);
                }

                return 1;
            }
        }

        WM_NCDESTROY => {
            SURFACES.with(|s| {
                s.borrow_mut().remove(&hwnd);
            });

            unsafe {
                RemoveWindowSubclass(hwnd, Some(surface_proc), uid);
            }
        }

        _ => {}
    }

    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

// Canvas Rendering
fn paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = zeroed();

        let window_dc = BeginPaint(hwnd, &mut ps);

        if window_dc.is_null() {
            return;
        }

        let mut r: RECT = zeroed();

        GetClientRect(hwnd, &mut r);

        let w = r.right - r.left;
        let h = r.bottom - r.top;

        if w <= 0 || h <= 0 {
            EndPaint(hwnd, &ps);
            return;
        }

        // 메모리 DC 및 Bitmap 생성
        let mem_dc = if w <= 8192 && h <= 8192 && (w as i64) * (h as i64) <= 16_777_216 {
            CreateCompatibleDC(window_dc)
        } else {
            null_mut()
        };

        let bitmap = if mem_dc.is_null() {
            null_mut()
        } else {
            CreateCompatibleBitmap(window_dc, w, h)
        };

        let old_bitmap = if bitmap.is_null() {
            null_mut()
        } else {
            SelectObject(mem_dc, bitmap)
        };
        let buffered = !old_bitmap.is_null() && (old_bitmap as isize) != -1;
        let dc = if buffered { mem_dc } else { window_dc };
        let font = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
        let old_font = if font.is_null() {
            null_mut()
        } else {
            SelectObject(dc, font)
        };

        SURFACES.with(|surfaces| {
            let surfaces = surfaces.borrow();

            let Some(s) = surfaces.get(&hwnd) else {
                return;
            };

            // Background
            let brush = CreateSolidBrush(color(s.background));

            if !brush.is_null() {
                FillRect(dc, &r, brush);
                DeleteObject(brush);
            }

            SetBkMode(dc, TRANSPARENT as i32);

            // Drawing Commands 재실행
            for cmd in &s.commands {
                match cmd {
                    Draw::Line(x, y, x2, y2, c, w) => {
                        let pen = CreatePen(PS_SOLID as i32, *w, color(*c));

                        if !pen.is_null() {
                            let old = SelectObject(dc, pen);

                            MoveToEx(dc, *x, *y, null_mut());

                            LineTo(dc, *x2, *y2);

                            SelectObject(dc, old);
                            DeleteObject(pen);
                        }
                    }

                    Draw::Shape(x, y, w, h, c, filled, ellipse) => {
                        let pen = CreatePen(PS_SOLID as i32, 1, color(*c));

                        let brush = if *filled {
                            CreateSolidBrush(color(*c))
                        } else {
                            GetStockObject(NULL_BRUSH)
                        };

                        if !pen.is_null() && !brush.is_null() {
                            let old_pen = SelectObject(dc, pen);

                            let old_brush = SelectObject(dc, brush);

                            if *ellipse {
                                Ellipse(dc, *x, *y, *x + *w, *y + *h);
                            } else {
                                Rectangle(dc, *x, *y, *x + *w, *y + *h);
                            }

                            SelectObject(dc, old_brush);
                            SelectObject(dc, old_pen);
                        }

                        if *filled && !brush.is_null() {
                            DeleteObject(brush);
                        }

                        if !pen.is_null() {
                            DeleteObject(pen);
                        }
                    }

                    Draw::Text(x, y, text, c) => {
                        SetTextColor(dc, color(*c));

                        TextOutW(dc, *x, *y, text.as_ptr(), text.len() as i32);
                    }
                }
            }
        });

        if !old_font.is_null() {
            SelectObject(dc, old_font);
        }

        // 메모리에서 완성한 화면을 한 번에 출력
        if buffered {
            BitBlt(window_dc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bitmap);
        }

        // GDI 리소스 정리
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }

        if !mem_dc.is_null() {
            DeleteDC(mem_dc);
        }

        EndPaint(hwnd, &ps);
    }
}

// Font 리소스 관리
struct Font(HFONT);

impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}

#[derive(Clone, Copy)]
struct Split {
    target: u16,

    min: i32,
    max: i32,

    drag: Option<(i32, i32)>,
}

#[derive(Default)]
pub(super) struct DesignerState {
    fonts: HashMap<u16, Font>,
    splits: HashMap<u16, Split>,
}

impl GuiRuntime {
    fn canvas_hwnd(&mut self, id: u16) -> Result<HWND, String> {
        let c = self.get_control(id)?;

        if c.kind != ControlKind::Canvas {
            return Err("Expected Canvas".into());
        }

        Ok(c.hwnd)
    }

    fn draw(&mut self, id: u16, cmd: Draw) -> Result<(), String> {
        let hwnd = self.canvas_hwnd(id)?;

        SURFACES.with(|s| {
            let mut s = s.borrow_mut();

            let scene = s.get_mut(&hwnd).ok_or("Missing Canvas")?;

            if scene.commands.len() >= 8192 {
                return Err("Too many drawing commands");
            }

            scene.commands.push(cmd);

            Ok(())
        })?;

        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }

        Ok(())
    }

    pub(crate) fn canvas_clear(&mut self, id: u16, c: u32) -> Result<(), String> {
        let hwnd = self.canvas_hwnd(id)?;

        SURFACES.with(|s| {
            let mut s = s.borrow_mut();

            let scene = s.get_mut(&hwnd).ok_or("Missing Canvas")?;

            scene.commands.clear();
            scene.background = c;

            Ok::<(), &str>(())
        })?;

        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }

        Ok(())
    }

    pub(crate) fn canvas_line(
        &mut self,
        id: u16,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        c: u32,
        w: i32,
    ) -> Result<(), String> {
        self.draw(id, Draw::Line(x, y, x2, y2, c, w))
    }

    pub(crate) fn canvas_shape(
        &mut self,
        id: u16,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        c: u32,
        filled: bool,
        ellipse: bool,
    ) -> Result<(), String> {
        self.draw(id, Draw::Shape(x, y, w, h, c, filled, ellipse))
    }

    pub(crate) fn canvas_text(
        &mut self,
        id: u16,
        x: i32,
        y: i32,
        text: &str,
        c: u32,
    ) -> Result<(), String> {
        let v: Vec<_> = text.encode_utf16().collect();

        if v.len() > 4096 {
            return Err("Canvas text too long".into());
        }

        self.draw(id, Draw::Text(x, y, v, c))
    }

    // Splitter 연결
    pub(crate) fn bind_splitter(
        &mut self,
        id: u16,
        target: u16,
        min: i32,
        max: i32,
    ) -> Result<(), String> {
        let splitter = self.get_control(id)?;
        let control = self.get_control(target)?;

        if splitter.kind != ControlKind::Splitter
            || splitter.parent != control.parent
            || target >= id
            || min > max
        {
            return Err("Splitter and target must share parent; target ID must be lower".into());
        }

        let (axis, sign, _) = self.splitter_dock_info(target)?;

        let (split_axis, split_sign, _) = self.splitter_dock_info(id)?;

        if (axis, sign) != (split_axis, split_sign) {
            return Err("Splitter and target must dock on same side".into());
        }

        self.designer.splits.insert(
            id,
            Split {
                target,
                min,
                max,
                drag: None,
            },
        );

        SURFACES.with(|s| {
            if let Some(s) = s.borrow_mut().get_mut(&splitter.hwnd) {
                s.horizontal = axis;
            }
        });

        Ok(())
    }

    // Splitter Drag 처리
    pub(super) fn handle_splitter_input(&mut self, id: u16, event: GuiEventKind, data: InputData) {
        let Some(mut split) = self.designer.splits.get(&id).copied() else {
            return;
        };

        let Ok((axis, sign, _)) = self.splitter_dock_info(split.target) else {
            self.designer.splits.remove(&id);

            return;
        };

        let pos = if axis { data.screen_x } else { data.screen_y };

        match event {
            GuiEventKind::MouseDown | GuiEventKind::DoubleClick if data.button == 1 => {
                if let Ok(r) = self.control_bounds(split.target) {
                    split.drag = Some((pos, if axis { r.w } else { r.h }));
                }
            }

            GuiEventKind::MouseMove | GuiEventKind::MouseUp => {
                let up = event == GuiEventKind::MouseUp && data.button == 1;

                if let Some((start, extent)) = split.drag {
                    if up || (data.buttons & 1) != 0 {
                        let value = (extent + sign * (pos - start)).clamp(split.min, split.max);

                        let _ = self.set_dock_extent(split.target, value);
                    }

                    if up || (data.buttons & 1) == 0 {
                        split.drag = None;
                    }
                }
            }

            _ => {}
        }

        self.designer.splits.insert(id, split);
    }

    pub(super) fn forget_designer_control(&mut self, id: u16) {
        self.designer.fonts.remove(&id);

        self.designer
            .splits
            .retain(|&key, s| key != id && s.target != id);
    }

    // Control 글꼴 변경
    pub(crate) fn control_font(
        &mut self,
        id: u16,
        face: &str,
        size: i32,
        bold: bool,
        italic: bool,
        underline: bool,
    ) -> Result<(), String> {
        let hwnd = self.get_control(id)?.hwnd;

        let mut name: Vec<u16> = face.encode_utf16().collect();

        if name.is_empty() || name.len() >= 32 || name.contains(&0) {
            return Err("Invalid font name".into());
        }

        name.push(0);

        unsafe {
            let dc = GetDC(hwnd);

            let dpi = if dc.is_null() {
                96
            } else {
                let value = GetDeviceCaps(dc, LOGPIXELSY as i32);

                ReleaseDC(hwnd, dc);

                value.max(1)
            };

            let font = CreateFontW(
                -((size * dpi) / 72).max(1),
                0,
                0,
                0,
                if bold { 700 } else { 400 },
                italic as u32,
                underline as u32,
                0,
                1,
                0,
                0,
                0,
                0,
                name.as_ptr(),
            );

            if font.is_null() {
                return Err("Cannot create font".into());
            }

            SendMessageW(hwnd, WM_SETFONT, font as usize, 1);

            self.designer.fonts.insert(id, Font(font));
        }

        Ok(())
    }
}
