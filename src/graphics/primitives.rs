use super::{Graphics, HEIGHT, WIDTH};

impl Graphics {
    pub fn line(&mut self, mut x1: i32, mut y1: i32, x2: i32, y2: i32, color: u8, style: &mut u16) {
        let dx = (x2 - x1).abs();
        let dy = -(y2 - y1).abs();

        let sx = if x1 < x2 { 1 } else { -1 };
        let sy = if y1 < y2 { 1 } else { -1 };

        let mut error = dx + dy;

        loop {
            // 스타일 마스크의 최상위 비트 검사
            if (*style & 0x8000) != 0 {
                self.pset(x1, y1, color);
            }

            *style = style.rotate_left(1);

            if x1 == x2 && y1 == y2 {
                break;
            }

            let e2 = error * 2;

            if e2 >= dy {
                error += dy;
                x1 += sx;
            }

            if e2 <= dx {
                error += dx;
                y1 += sy;
            }
        }

        self.last_point = (x2, y2);
    }

    pub fn rectangle(
        &mut self,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        color: u8,
        filled: bool,
        mut style: u16
    ) {
        let left = x1.min(x2);
        let right = x1.max(x2);

        let top = y1.min(y2);
        let bottom = y1.max(y2);

        if filled {
            // 화면 범위 안쪽으로 제한
            let left = left.max(0);
            let right = right.min((WIDTH as i32) - 1);

            let top = top.max(0);
            let bottom = bottom.min((HEIGHT as i32) - 1);

            for y in top..=bottom {
                for x in left..=right {
                    self.pset(x, y, color);
                }
            }
        } else {
            self.line(left, top, right, top, color, &mut style);

            self.line(right, top, right, bottom, color, &mut style);

            self.line(right, bottom, left, bottom, color, &mut style);

            self.line(left, bottom, left, top, color, &mut style);
        }

        self.last_point = (x2, y2);
    }

    pub fn circle(&mut self, cx: i32, cy: i32, radius: i32, color: u8) {
        let mut x = radius;
        let mut y = 0;

        let mut error = 1 - radius;

        while x >= y {
            self.pset(cx + x, cy + y, color);
            self.pset(cx + y, cy + x, color);

            self.pset(cx - y, cy + x, color);
            self.pset(cx - x, cy + y, color);

            self.pset(cx - x, cy - y, color);
            self.pset(cx - y, cy - x, color);

            self.pset(cx + y, cy - x, color);
            self.pset(cx + x, cy - y, color);

            y += 1;

            if error < 0 {
                error += 2 * y + 1;
            } else {
                x -= 1;

                error += 2 * (y - x) + 1;
            }
        }

        self.last_point = (cx, cy);
    }

    pub fn paint(&mut self, x: i32, y: i32, color: u8, border: u8) {
        self.last_point = (x, y);

        if x < 0 || y < 0 || x >= (WIDTH as i32) || y >= (HEIGHT as i32) {
            return;
        }

        let view = self.view;
        let page = &mut self.pages[self.active_page];

        let mut visited = vec![false; WIDTH * HEIGHT];
        let mut stack = vec![(x, y)];

        while let Some((x, y)) = stack.pop() {
            if !view.contains(x, y) {
                continue;
            }

            let offset = (y as usize) * WIDTH + (x as usize);

            if visited[offset] {
                continue;
            }

            visited[offset] = true;

            // 경계색을 만나면 중단
            if page[offset] == border {
                continue;
            }

            page[offset] = color;

            stack.push((x + 1, y));
            stack.push((x - 1, y));
            stack.push((x, y + 1));
            stack.push((x, y - 1));
        }
    }

    pub fn ellipse(
        &mut self,
        cx: i32,
        cy: i32,
        radius: f64,
        color: u8,
        start: f64,
        end: f64,
        aspect: f64
    ) -> Result<(), String> {
        use std::f64::consts::TAU;

        if
            !radius.is_finite() ||
            !aspect.is_finite() ||
            !start.is_finite() ||
            !end.is_finite() ||
            radius < 0.0 ||
            aspect <= 0.0 ||
            start.abs() > TAU + 0.000001 ||
            end.abs() > TAU + 0.000001
        {
            return Err("Illegal function call".into());
        }

        let (rx, ry) = if aspect <= 1.0 {
            (radius, radius * aspect)
        } else {
            (radius / aspect, radius)
        };

        let (sx, sy, _, _) = self.mapping();

        let rx = rx * sx.abs();
        let ry = ry * sy.abs();

        if !rx.is_finite() || !ry.is_finite() || rx > 32767.0 || ry > 32767.0 {
            return Err("Overflow".into());
        }

        let start_angle = start.abs().min(TAU);
        let mut end_angle = end.abs().min(TAU);

        if end_angle < start_angle {
            end_angle += TAU;
        }

        let span = end_angle - start_angle;

        let steps = (span * rx.max(ry)).ceil().clamp(1.0, 65536.0) as usize;

        let mut previous = None;
        let mut first = (cx, cy);

        for i in 0..=steps {
            let angle = start_angle + (span * (i as f64)) / (steps as f64);

            let x = cx + ((rx * angle.cos()).round() as i32);

            let y = cy - ((ry * angle.sin()).round() as i32);

            if let Some((px, py)) = previous {
                let mut style = 0xffff;

                self.line(px, py, x, y, color, &mut style);
            } else {
                first = (x, y);

                self.pset(x, y, color);
            }

            previous = Some((x, y));
        }

        // 음수 시작 각도: 중심점과 연결
        if start < 0.0 {
            let mut style = 0xffff;

            self.line(cx, cy, first.0, first.1, color, &mut style);
        }

        // 음수 종료 각도: 중심점과 연결
        if end < 0.0 {
            if let Some((x, y)) = previous {
                let mut style = 0xffff;

                self.line(cx, cy, x, y, color, &mut style);
            }
        }

        self.last_point = (cx, cy);

        Ok(())
    }
}
