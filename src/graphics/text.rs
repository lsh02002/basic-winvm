use font8x8::{UnicodeFonts, BASIC_FONTS};

use super::{Graphics, HEIGHT, TEXT_COLS, TEXT_ROWS, WIDTH};

impl Graphics {
    pub fn draw_char(&mut self, col: usize, row: usize, ch: char) {
        if col >= TEXT_COLS || row >= TEXT_ROWS {
            return;
        }

        let glyph = BASIC_FONTS
            .get(ch)
            .or_else(|| BASIC_FONTS.get('?'))
            .unwrap_or([0; 8]);

        let px = col * 8;
        let py = row * 8;

        for (dy, bits) in glyph.iter().enumerate() {
            for dx in 0..8 {
                let color = if (bits & (1u8 << dx)) != 0 {
                    self.foreground
                } else {
                    self.background
                };

                self.raw_pset((px + dx) as i32, (py + dy) as i32, color);
            }
        }
    }

    pub fn scroll_text(&mut self) {
        let page = &mut self.pages[self.active_page];

        let line_size = WIDTH * 8;

        page.copy_within(line_size.., 0);

        let start = page.len() - line_size;

        page[start..].fill(self.background);
    }

    pub(super) fn draw_key_labels(&mut self) {
        if !self.key_labels {
            return;
        }

        let labels = "1 F1    2 F2    3 F3    4 F4    5 F5";

        let mut chars = labels.chars();

        for col in 0..TEXT_COLS {
            let ch = chars.next().unwrap_or(' ');

            let glyph = BASIC_FONTS.get(ch).unwrap_or([0; 8]);

            for (dy, bits) in glyph.iter().enumerate() {
                for dx in 0..8 {
                    let x = col * 8 + dx;
                    let y = HEIGHT - 8 + dy;

                    let color = if (bits & (1u8 << dx)) != 0 {
                        0x000000
                    } else {
                        0xaaaaaa
                    };

                    self.framebuffer[y * WIDTH + x] = color;
                }
            }
        }
    }

    pub fn screen_char(&self, row: usize, col: usize) -> Result<u8, String> {
        if row == 0 || col == 0 || row > TEXT_ROWS || col > TEXT_COLS {
            return Err("Illegal function call".into());
        }

        let px = (col - 1) * 8;
        let py = (row - 1) * 8;

        let page = &self.pages[self.active_page];

        let mut pixels = [0u8; 64];

        for y in 0..8 {
            for x in 0..8 {
                pixels[y * 8 + x] = page[(py + y) * WIDTH + px + x];
            }
        }

        // 단색 영역은 공백
        if pixels.iter().all(|p| *p == pixels[0]) {
            return Ok(32);
        }

        for code in 33u8..=126 {
            let Some(glyph) = BASIC_FONTS.get(code as char) else {
                continue;
            };

            let mut fg = None;
            let mut bg = None;

            let mut valid = true;

            for y in 0..8 {
                for x in 0..8 {
                    let pixel = pixels[y * 8 + x];

                    let target = if (glyph[y] & (1u8 << x)) != 0 {
                        &mut fg
                    } else {
                        &mut bg
                    };

                    if let Some(color) = *target {
                        if color != pixel {
                            valid = false;
                            break;
                        }
                    } else {
                        *target = Some(pixel);
                    }
                }

                if !valid {
                    break;
                }
            }

            if valid && fg.is_some() && bg.is_some() && fg != bg {
                return Ok(code);
            }
        }

        // 문자로 인식할 수 없는 그래픽
        Ok(0)
    }
}
