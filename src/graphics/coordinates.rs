use super::{Graphics, HEIGHT, WIDTH};

#[derive(Debug, Clone, Copy)]
pub struct ViewRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub screen: bool,
}

impl Default for ViewRect {
    fn default() -> Self {
        Self {
            left: 0,
            top: 0,
            right: (WIDTH as i32) - 1,
            bottom: (HEIGHT as i32) - 1,
            screen: true,
        }
    }
}

impl ViewRect {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WorldRect {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub screen: bool,
}

impl Graphics {
    pub fn set_view(
        &mut self,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        screen: bool,
        fill: Option<u8>,
        border: Option<u8>
    ) -> Result<(), String> {
        let left = x1.min(x2);
        let right = x1.max(x2);

        let top = y1.min(y2);
        let bottom = y1.max(y2);

        if
            left < 0 ||
            top < 0 ||
            right >= (WIDTH as i32) ||
            bottom >= (HEIGHT as i32) ||
            left == right ||
            top == bottom
        {
            return Err("Illegal function call".into());
        }

        if let Some(color) = fill {
            for y in top..=bottom {
                for x in left..=right {
                    self.raw_pset(x, y, color);
                }
            }
        }

        if let Some(color) = border {
            for x in left - 1..=right + 1 {
                self.raw_pset(x, top - 1, color);
                self.raw_pset(x, bottom + 1, color);
            }

            for y in top - 1..=bottom + 1 {
                self.raw_pset(left - 1, y, color);
                self.raw_pset(right + 1, y, color);
            }
        }

        self.view = ViewRect {
            left,
            top,
            right,
            bottom,
            screen,
        };

        self.last_point = ((left + right) / 2, (top + bottom) / 2);

        Ok(())
    }

    pub fn reset_view(&mut self) {
        self.view = ViewRect::default();

        self.last_point = ((WIDTH as i32) / 2, (HEIGHT as i32) / 2);
    }

    pub fn set_window(
        &mut self,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        screen: bool
    ) -> Result<(), String> {
        if ![x1, y1, x2, y2].iter().all(|n| n.is_finite()) {
            return Err("Illegal function call".into());
        }

        let dx = x2 - x1;
        let dy = y2 - y1;

        if
            !dx.is_finite() ||
            !dy.is_finite() ||
            dx <= 0.0 ||
            dy <= 0.0 ||
            !(1.0 / dx).is_finite() ||
            !(1.0 / dy).is_finite()
        {
            return Err("invalid WINDOW coordinates".into());
        }

        self.world = Some(WorldRect {
            x1,
            y1,
            x2,
            y2,
            screen,
        });

        Ok(())
    }

    pub fn reset_window(&mut self) {
        self.world = None;
    }

    pub(super) fn mapping(&self) -> (f64, f64, f64, f64) {
        if let Some(world) = self.world {
            let v = self.view;
            let sx = ((v.right - v.left) as f64) / (world.x2 - world.x1);
            let sy = ((v.bottom - v.top) as f64) / (world.y2 - world.y1);
            let ox = (v.left as f64) - world.x1 * sx;

            if world.screen {
                let oy = (v.top as f64) - world.y1 * sy;

                (sx, sy, ox, oy)
            } else {
                let oy = (v.bottom as f64) + world.y1 * sy;

                (sx, -sy, ox, oy)
            }
        } else if self.view.screen {
            (1.0, 1.0, 0.0, 0.0)
        } else {
            (1.0, 1.0, self.view.left as f64, self.view.top as f64)
        }
    }

    pub fn map_coord(
        &self,
        x: f64,
        y: f64,
        relative: bool,
        anchor: (i32, i32)
    ) -> Result<(i32, i32), String> {
        let (sx, sy, ox, oy) = self.mapping();
        let (px, py) = if relative {
            ((anchor.0 as f64) + x * sx, (anchor.1 as f64) + y * sy)
        } else {
            (x * sx + ox, y * sy + oy)
        };

        let px = px.round();
        let py = py.round();

        if
            !px.is_finite() ||
            !py.is_finite() ||
            !(-32768.0..=32767.0).contains(&px) ||
            !(-32768.0..=32767.0).contains(&py)
        {
            return Err("Overflow".into());
        }

        Ok((px as i32, py as i32))
    }

    pub fn point_position(&self, mode: i32) -> Result<f64, String> {
        let (px, py) = self.last_point;
        let (sx, sy, ox, oy) = self.mapping();
        let (lx, ly) = if self.world.is_some() {
            (((px as f64) - ox) / sx, ((py as f64) - oy) / sy)
        } else {
            (px as f64, py as f64)
        };

        match mode {
            0 => Ok(px as f64),
            1 => Ok(py as f64),
            2 => Ok(lx),
            3 => Ok(ly),

            _ => Err("Illegal function call".into()),
        }
    }
}
