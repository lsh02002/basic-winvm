// Clock, beeper and existing sound instructions.
#[cfg(windows)]
use super::win_beep;
use super::{Op, Value, Vm, VmStatus, Write};

impl Vm {
    pub(super) fn execute_system(
        &mut self,
        opcode: Op,
        out: &mut impl Write,
    ) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            Beep => {
                self.beep(out)?;
            }

            SetTime => {
                let text = self.pop_text()?;
                self.set_time_string(&text)?;
            }

            PlayMusic => {
                let value = self.pop()?;
                let Value::Text(source) = value else {
                    return Err("type mismatch".into());
                };

                self.music.play(&source)?;
            }

            Sound => {
                let duration = self.pop_number()?;
                let frequency = self.pop_number()?;

                // 주파수 검사
                if !frequency.is_finite() || !(37.0..=32767.0).contains(&frequency) {
                    return Err("illegal function call".into());
                }

                // 재생 시간 검사
                if !duration.is_finite() || !(0.0..=65535.0).contains(&duration) {
                    return Err("illegal function call".into());
                }

                // GW-BASIC 클럭 틱 -> 밀리초
                let ms = ((duration * 1000.0) / 18.2).round() as u64;

                crate::music::play_tone(frequency.round() as u32, ms)?;
            }
            _ => unreachable!("opcode routed to wrong system handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn beep(&mut self, out: &mut impl Write) -> Result<(), String> {
        out.flush().map_err(|e| e.to_string())?;

        #[cfg(windows)]
        {
            // 800Hz, 150ms
            let success = unsafe { win_beep(800, 150) };

            if success != 0 {
                return Ok(());
            }
        }

        // 다른 운영체제 또는 Beep 실패 시 터미널 벨
        write!(out, "\x07").map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;

        Ok(())
    }

    pub(super) fn host_seconds() -> f64 {
        use chrono::Timelike;

        let now = chrono::Local::now();

        (now.num_seconds_from_midnight() as f64) + (now.nanosecond() as f64) / 1_000_000_000.0
    }

    pub(super) fn clock_seconds(&self) -> f64 {
        (Self::host_seconds() + self.clock_offset).rem_euclid(86400.0)
    }

    pub(super) fn time_string(&self) -> String {
        let seconds = self.clock_seconds() as u32;

        let hour = seconds / 3600;
        let minute = (seconds % 3600) / 60;
        let second = seconds % 60;

        format!("{hour:02}:{minute:02}:{second:02}")
    }

    pub(super) fn set_time_string(&mut self, text: &str) -> Result<(), String> {
        let parts: Vec<&str> = text.trim().split(':').collect();

        if parts.len() != 2 && parts.len() != 3 {
            return Err("Illegal function call".into());
        }

        let hour = parts[0]
            .parse::<u32>()
            .map_err(|_| "Illegal function call")?;
        let minute = parts[1]
            .parse::<u32>()
            .map_err(|_| "Illegal function call")?;
        let second = if parts.len() == 3 {
            parts[2]
                .parse::<u32>()
                .map_err(|_| "Illegal function call")?
        } else {
            0
        };

        if hour > 23 || minute > 59 || second > 59 {
            return Err("Illegal function call".into());
        }

        let target = (hour * 3600 + minute * 60 + second) as f64;

        self.clock_offset = target - Self::host_seconds();

        Ok(())
    }
}
