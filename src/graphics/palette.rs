use super::{Graphics, PALETTE};

impl Graphics {
    pub fn set_palette(&mut self, attribute: usize, color: usize) -> Result<(), String> {
        if attribute >= 16 || color >= 64 {
            return Err("Illegal function call".into());
        }

        let r = (((color & 4) != 0) as u32) * 170 + (((color & 32) != 0) as u32) * 85;

        let g = (((color & 2) != 0) as u32) * 170 + (((color & 16) != 0) as u32) * 85;

        let b = (((color & 1) != 0) as u32) * 170 + (((color & 8) != 0) as u32) * 85;

        self.palette[attribute] = (r << 16) | (g << 8) | b;

        Ok(())
    }

    pub fn reset_palette(&mut self) {
        self.palette = PALETTE;
    }

    pub fn max_color(&self) -> usize {
        if self.mode == 1 {
            3
        } else {
            15
        }
    }

    pub fn set_cga_color(&mut self, background: Option<u8>, palette: Option<u8>) {
        if let Some(bg) = background {
            self.palette[0] = PALETTE[(bg & 15) as usize];
        }

        if let Some(palette) = palette {
            if (palette & 1) == 0 {
                self.palette[1] = PALETTE[2];
                self.palette[2] = PALETTE[4];
                self.palette[3] = PALETTE[6];
            } else {
                self.palette[1] = PALETTE[3];
                self.palette[2] = PALETTE[5];
                self.palette[3] = PALETTE[15];
            }
        }

        self.foreground = 3;
        self.background = 0;
    }
}
