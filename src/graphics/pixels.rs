use super::{Graphics, HEIGHT, WIDTH};

impl Graphics {
    pub fn raw_pset(&mut self, x: i32, y: i32, color: u8) {
        if x < 0 || y < 0 || x >= (WIDTH as i32) || y >= (HEIGHT as i32) {
            return;
        }

        let offset = (y as usize) * WIDTH + (x as usize);
        let mask = self.max_color() as u8;

        self.pages[self.active_page][offset] = color & mask;
    }

    pub fn pset(&mut self, x: i32, y: i32, color: u8) {
        if self.view.contains(x, y) {
            self.raw_pset(x, y, color);
        }
    }

    pub fn point(&self, x: i32, y: i32) -> i32 {
        if !self.view.contains(x, y) {
            return -1;
        }

        if x < 0 || y < 0 || x >= (WIDTH as i32) || y >= (HEIGHT as i32) {
            return -1;
        }

        let offset = (y as usize) * WIDTH + (x as usize);

        self.pages[self.active_page][offset] as i32
    }

    pub fn cls(&mut self) {
        let view = self.view;
        let page = &mut self.pages[self.active_page];

        for y in view.top..=view.bottom {
            let start = (y as usize) * WIDTH + (view.left as usize);

            let end = (y as usize) * WIDTH + (view.right as usize) + 1;

            page[start..end].fill(self.background);
        }

        self.last_point = ((view.left + view.right) / 2, (view.top + view.bottom) / 2);
    }
}
