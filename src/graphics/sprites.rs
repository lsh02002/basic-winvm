use super::{Graphics, HEIGHT, WIDTH};

#[derive(Debug, Clone, Copy)]
pub enum PutMode {
    Pset,
    Preset,
    And,
    Or,
    Xor,
}

impl PutMode {
    pub fn decode(value: usize) -> Result<Self, String> {
        match value {
            0 => Ok(Self::Pset),
            1 => Ok(Self::Preset),
            2 => Ok(Self::And),
            3 => Ok(Self::Or),
            4 => Ok(Self::Xor),

            _ => Err("invalid PUT mode".into()),
        }
    }

    pub fn apply(self, dst: u8, src: u8) -> u8 {
        match self {
            Self::Pset => src,
            Self::Preset => src ^ 0x0f,
            Self::And => dst & src,
            Self::Or => dst | src,
            Self::Xor => dst ^ src,
        }
    }
}

pub fn sprite_layout(words: &[i16], bpp: usize) -> Result<(usize, usize, usize), String> {
    if !matches!(bpp, 1 | 2 | 4) {
        return Err("invalid sprite bpp".into());
    }

    if words.len() < 2 {
        return Err("invalid sprite header".into());
    }

    let width_bits = words[0] as u16 as usize;
    let height = words[1] as u16 as usize;

    if width_bits == 0 || width_bits % bpp != 0 {
        return Err("invalid sprite width".into());
    }

    let width = width_bits / bpp;

    if width > WIDTH || height == 0 || height > HEIGHT {
        return Err("invalid sprite dimensions".into());
    }

    // 화면 모드별 한 행의 바이트 계산
    let row_bytes = (width * bpp + 7) / 8;

    let data_bytes = row_bytes * height;

    // 헤더 2워드 + 이미지 데이터
    let word_count = 2 + (data_bytes + 1) / 2;

    Ok((width, height, word_count))
}

pub fn sprite_bpp(mode: u8) -> usize {
    match mode {
        1 => 2,
        2 => 1,
        _ => 4,
    }
}

impl Graphics {
    pub fn get_sprite(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) -> Result<Vec<i16>, String> {
        let left = x1.min(x2);
        let right = x1.max(x2);

        let top = y1.min(y2);
        let bottom = y1.max(y2);

        if !self.view.contains(left, top) || !self.view.contains(right, bottom) {
            return Err("Illegal function call: GET out of bounds".into());
        }

        let width = (right - left + 1) as usize;
        let height = (bottom - top + 1) as usize;

        // 화면 모드별 픽셀당 비트
        let bpp = sprite_bpp(self.mode as u8);
        // 한 행의 바이트 수
        let row_bytes = (width * bpp + 7) / 8;
        let data_bytes = row_bytes * height;
        let mut bytes = Vec::with_capacity(4 + data_bytes + 1);

        // 스프라이트 헤더
        bytes.extend_from_slice(&((width * bpp) as u16).to_le_bytes());
        bytes.extend_from_slice(&(height as u16).to_le_bytes());
        // 이미지 데이터 공간 확보
        bytes.resize(4 + data_bytes, 0);

        let mask = ((1u16 << bpp) - 1) as u8;

        // 화면 모드에 맞춰 픽셀 압축
        for y in 0..height {
            for x in 0..width {
                let color = self.point(left + (x as i32), top + (y as i32)) as u8;
                let bit = x * bpp;
                let index = 4 + y * row_bytes + bit / 8;
                let shift = 8 - bpp - (bit % 8);

                bytes[index] |= (color & mask) << shift;
            }
        }

        // 16bit 단위 정렬
        if bytes.len() % 2 != 0 {
            bytes.push(0);
        }

        let words = bytes
            .chunks_exact(2)
            .map(|b| { i16::from_le_bytes([b[0], b[1]]) })
            .collect();

        self.last_point = (x2, y2);

        Ok(words)
    }

    pub fn put_sprite(
        &mut self,
        x: i32,
        y: i32,
        words: &[i16],
        mode: PutMode
    ) -> Result<(), String> {
        let bpp = sprite_bpp(self.mode as u8);
        let (width, height, required) = sprite_layout(words, bpp)?;

        if words.len() < required {
            return Err("sprite array too small".into());
        }

        let row_bytes = (width * bpp + 7) / 8;
        let mask = ((1u16 << bpp) - 1) as u8;

        for sy in 0..height {
            for sx in 0..width {
                let dx = x + (sx as i32);
                let dy = y + (sy as i32);

                // 화면 밖은 클리핑
                if !self.view.contains(dx, dy) {
                    continue;
                }

                // 픽셀의 비트 위치
                let bit = sx * bpp;
                // 이미지 데이터 내의 바이트 위치
                let byte_index = sy * row_bytes + bit / 8;
                // 헤더 2워드 제외 후 데이터 읽기
                let word_index = 2 + byte_index / 2;
                let word = *words.get(word_index).ok_or("sprite array too small")?;
                let bytes = word.to_le_bytes();
                let byte = bytes[byte_index % 2];
                // 픽셀 비트 추출
                let shift = 8 - bpp - (bit % 8);
                let src = (byte >> shift) & mask;
                // 현재 화면 픽셀
                let dst = self.point(dx, dy) as u8;
                // PSET / PRESET / AND / OR / XOR
                let color = mode.apply(dst, src) & mask;

                self.pset(dx, dy, color);
            }
        }

        self.last_point = (x, y);

        Ok(())
    }

    pub fn sprite_bits_per_pixel(&self) -> usize {
        sprite_bpp(self.mode as u8)
    }

    // fn read_sprite_pixel(
    //     words: &[i16],
    //     row_bytes: usize,
    //     bpp: usize,
    //     x: usize,
    //     y: usize
    // ) -> Result<u8, String> {
    //     let bit = x * bpp;
    //     // 헤더 4바이트 포함
    //     let byte_offset = 4 + y * row_bytes + bit / 8;
    //     let word_index = byte_offset / 2;
    //     let word = words.get(word_index).ok_or("sprite array too small")?;
    //     let bytes = word.to_le_bytes();
    //     let byte = bytes[byte_offset % 2];
    //     let shift = 8 - bpp - (bit % 8);
    //     let mask = ((1u16 << bpp) - 1) as u8;

    //     Ok((byte >> shift) & mask)
    // }
}
