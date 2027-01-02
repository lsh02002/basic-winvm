use std::collections::VecDeque;
use std::time::{Duration, Instant};

use minifb::{Scale, Window, WindowOptions};

use super::{Graphics, ViewRect, HEIGHT, PAGE_COUNT, PALETTE, WIDTH};

impl Graphics {
    pub fn new() -> Result<Self, String> {
        let mut window = Window::new(
            "BASIC VM - SCREEN 7",
            WIDTH,
            HEIGHT,
            WindowOptions {
                scale: Scale::X2,
                resize: false,
                ..WindowOptions::default()
            },
        )
        .map_err(|e| e.to_string())?;

        window.set_target_fps(0);

        Ok(Self {
            window,

            pages: vec![vec![0; WIDTH * HEIGHT]; PAGE_COUNT],

            framebuffer: vec![0; WIDTH * HEIGHT],

            active_page: 0,
            visible_page: 0,

            foreground: 15,
            background: 0,

            last_present: Instant::now(),
            last_point: (160, 100),

            palette: PALETTE,
            key_labels: false,
            key_events: VecDeque::new(),
            view: ViewRect::default(),
            world: None,

            mode: 7,
        })
    }

    pub fn present(&mut self) -> Result<(), String> {
        let page = &self.pages[self.visible_page];

        for (pixel, &color) in self.framebuffer.iter_mut().zip(page.iter()) {
            *pixel = self.palette[color as usize];
        }

        // KEY ON 상태라면 하단 기능 키 표시
        self.draw_key_labels();
        self.window
            .update_with_buffer(&self.framebuffer, WIDTH, HEIGHT)
            .map_err(|e| e.to_string())?;
        // 화면 갱신 직후 키 수집
        self.collect_keys();
        self.last_present = Instant::now();

        Ok(())
    }

    pub fn tick(&mut self) -> Result<(), String> {
        if !self.window.is_open() {
            return Err("Interrupted".into());
        }

        // 화면 갱신은 초당 약 60회
        if self.last_present.elapsed() >= Duration::from_millis(16) {
            self.present()?;
        }

        Ok(())
    }

    pub fn wait_until_closed(&mut self) -> Result<(), String> {
        while self.window.is_open() {
            self.present()?;

            std::thread::sleep(Duration::from_millis(16));
        }

        Ok(())
    }

    pub fn pcopy(&mut self, source: usize, destination: usize) -> Result<(), String> {
        if source >= self.pages.len() || destination >= self.pages.len() {
            return Err("illegal screen page".into());
        }

        if source != destination {
            self.pages[destination] = self.pages[source].clone();
        }

        Ok(())
    }

    pub fn set_mode(&mut self, mode: i32) {
        if self.mode == mode {
            return;
        }

        self.mode = mode;

        self.active_page = 0;
        self.visible_page = 0;

        self.view = ViewRect::default();
        self.world = None;
        self.last_point = (160, 100);
        self.palette = PALETTE;

        for page in &mut self.pages {
            page.fill(0);
        }

        self.background = 0;

        match mode {
            1 => {
                self.foreground = 3;
                self.set_cga_color(Some(0), Some(1));
            }

            _ => {
                self.foreground = 15;
            }
        }
    }
}
