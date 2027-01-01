use std::collections::VecDeque;
use std::time::Instant;

use crossterm::event::KeyEvent;
use minifb::Window;

mod display;
mod pixels;
mod primitives;
mod sprites;
mod text;
mod input;
mod coordinates;
mod draw;
mod palette;

#[cfg(test)]
mod tests;

pub use self::coordinates::{ViewRect, WorldRect};
pub use self::sprites::{sprite_bpp, sprite_layout, PutMode};

pub const TEXT_COLS: usize = WIDTH / 8;
pub const TEXT_ROWS: usize = HEIGHT / 8;

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 200;
pub const PAGE_COUNT: usize = 8;

pub const PALETTE: [u32; 16] = [
    0x000000, 0x0000aa, 0x00aa00, 0x00aaaa, 0xaa0000, 0xaa00aa, 0xaa5500, 0xaaaaaa, 0x555555, 0x5555ff,
    0x55ff55, 0x55ffff, 0xff5555, 0xff55ff, 0xffff55, 0xffffff,
];

pub struct Graphics {
    window: Window,

    pages: Vec<Vec<u8>>,
    framebuffer: Vec<u32>,

    pub active_page: usize,
    pub visible_page: usize,

    pub foreground: u8,
    pub background: u8,

    last_present: Instant,

    pub last_point: (i32, i32),
    pub palette: [u32; 16],
    pub key_labels: bool,

    key_events: VecDeque<KeyEvent>,
    pub view: ViewRect,
    pub world: Option<WorldRect>,

    pub mode: i32,
}
