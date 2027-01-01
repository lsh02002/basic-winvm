// Raw terminal input and key traps.
use super::{
    Vm,
    VmStatus,
    Op,
    Value,
    Write,
    io,
    Duration,
    event,
    Event,
    KeyCode,
    KeyEventKind,
    KeyModifiers,
    enable_raw_mode,
    disable_raw_mode,
    KeyEvent,
    KeyMode,
    ReturnFrame,
    IsTerminal,
};

impl Vm {
    pub(super) fn execute_keyboard(
        &mut self,
        opcode: Op,
        out: &mut impl Write
    ) -> Result<VmStatus, String> {
        use Op::*;
        match opcode {
            InkeyString => {
                out.flush().map_err(|e| e.to_string())?;

                let key = self.read_inkey()?;

                self.stack.push(Value::Text(key));
            }

            InputDollar => {
                let count = self.pop_number()?;

                if !count.is_finite() || count.fract() != 0.0 || !(0.0..=255.0).contains(&count) {
                    return Err("illegal INPUT$ length".into());
                }

                out.flush().map_err(|e| e.to_string())?;

                let value = self.read_input_chars(count as usize)?;

                self.stack.push(Value::Text(value));
            }

            OnKeyGosub => {
                let target = self.arg()?;
                let index = self.pop_key_index()?;

                self.key_traps[index].target = Some(target);
                self.key_traps[index].pending = false;
            }

            ClearKeyHandler => {
                let index = self.pop_key_index()?;

                self.key_traps[index].target = None;
                self.key_traps[index].pending = false;
            }

            KeyOn => {
                let index = self.pop_key_index()?;

                self.key_traps[index].mode = KeyMode::On;
            }

            KeyOff => {
                let index = self.pop_key_index()?;

                self.key_traps[index].mode = KeyMode::Off;
                self.key_traps[index].pending = false;
            }

            KeyStop => {
                let index = self.pop_key_index()?;

                self.key_traps[index].mode = KeyMode::Stop;
            }

            KeyDefine => {
                let text = match self.pop()? {
                    Value::Text(text) => text,
                    _ => {
                        return Err("Type mismatch".into());
                    }
                };

                let index = self.pop_key_index()?;

                if index < 14 {
                    return Err("KEY 1-10 macro definitions not implemented".into());
                }

                let bytes: Vec<u32> = text
                    .chars()
                    .map(|ch| ch as u32)
                    .collect();

                if bytes.len() != 2 || bytes[0] != 0 || bytes[1] > 255 {
                    return Err("Illegal function call: invalid KEY definition".into());
                }

                self.custom_keys[index - 14] = Some(bytes[1] as u8);
                self.key_traps[index].pending = false;
            }

            KeyDisplay => {
                let enabled = self.arg()? != 0;
                self.key_labels = enabled;
                if let Some(graphics) = self.graphics.as_mut() {
                    graphics.key_labels = enabled;
                }
            }
            _ => unreachable!("opcode routed to wrong keyboard handler"),
        }
        Ok(VmStatus::Running)
    }

    pub(super) fn enter_raw_mode(&mut self) -> Result<(), String> {
        if !self.raw_mode {
            enable_raw_mode().map_err(|e| e.to_string())?;

            self.raw_mode = true;
        }

        Ok(())
    }

    pub(super) fn leave_raw_mode(&mut self) -> Result<(), String> {
        if self.raw_mode {
            disable_raw_mode().map_err(|e| e.to_string())?;

            self.raw_mode = false;
        }

        Ok(())
    }

    pub(super) fn read_inkey(&mut self) -> Result<String, String> {
        while let Some(key) = self.next_input_key(false)? {
            let value = match key.code {
                KeyCode::Char(c) => c.to_string(),

                KeyCode::Enter => "\r".into(),
                KeyCode::Esc => "\x1b".into(),
                KeyCode::Backspace => "\x08".into(),
                KeyCode::Tab => "\t".into(),

                KeyCode::Up => "\0H".into(),
                KeyCode::Down => "\0P".into(),
                KeyCode::Left => "\0K".into(),
                KeyCode::Right => "\0M".into(),

                KeyCode::F(n) if (1..=10).contains(&n) => { format!("\0{}", char::from(58 + n)) }

                _ => {
                    continue;
                }
            };

            return Ok(value);
        }

        Ok(String::new())
    }

    pub(super) fn read_input_chars(&mut self, count: usize) -> Result<String, String> {
        let mut result = String::new();

        while result.chars().count() < count {
            let Some(key) = self.next_input_key(true)? else {
                continue;
            };

            let ch = match key.code {
                KeyCode::Char(c) => c,
                KeyCode::Enter => '\r',
                KeyCode::Tab => '\t',
                KeyCode::Esc => '\x1b',
                KeyCode::Backspace => '\x08',

                _ => {
                    continue;
                }
            };

            result.push(ch);
        }

        Ok(result)
    }

    pub(super) fn pop_key_index(&mut self) -> Result<usize, String> {
        let n = self.pop_number()?;

        if !n.is_finite() || n.fract() != 0.0 || !(1.0..=20.0).contains(&n) {
            return Err("Illegal key number".into());
        }

        Ok((n as usize) - 1)
    }

    pub(super) fn key_index(&self, key: &KeyEvent) -> Option<usize> {
        match key.code {
            KeyCode::F(n) if (1..=10).contains(&n) => {
                return Some((n as usize) - 1);
            }
            KeyCode::Up => {
                return Some(10);
            }
            KeyCode::Left => {
                return Some(11);
            }
            KeyCode::Right => {
                return Some(12);
            }
            KeyCode::Down => {
                return Some(13);
            }
            _ => {}
        }

        // 현재 사용자 정의 키는 modifier 0만 지원
        if !key.modifiers.is_empty() {
            return None;
        }

        let scan = Self::scan_code(key.code)?;

        self.custom_keys
            .iter()
            .position(|entry| *entry == Some(scan))
            .map(|index| index + 14)
    }

    pub(super) fn read_terminal_key(&mut self, blocking: bool) -> Result<Option<KeyEvent>, String> {
        if self.graphics.is_some() {
            loop {
                let graphics = self.graphics.as_mut().ok_or("graphics unavailable")?;
                graphics.tick()?;
                if let Some(key) = graphics.pop_key() {
                    if
                        key.modifiers.contains(KeyModifiers::CONTROL) &&
                        matches!(key.code, KeyCode::Char('c' | 'C'))
                    {
                        return Err("Interrupted".into());
                    }
                    return Ok(Some(key));
                }
                if !blocking {
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        self.enter_raw_mode()?;

        loop {
            if !blocking && !event::poll(Duration::ZERO).map_err(|e| e.to_string())? {
                return Ok(None);
            }

            if let Event::Key(key) = event::read().map_err(|e| e.to_string())? {
                if key.kind == KeyEventKind::Release {
                    continue;
                }

                if
                    key.modifiers.contains(KeyModifiers::CONTROL) &&
                    matches!(key.code, KeyCode::Char('c' | 'C'))
                {
                    return Err("Interrupted".into());
                }

                return Ok(Some(key));
            }
        }
    }

    pub(super) fn record_key_trap(&mut self, key: &KeyEvent) -> bool {
        // 오류 처리 중에는 키 이벤트를 발생시키지 않음
        if self.error_frame.is_some() {
            return false;
        }

        let Some(index) = self.key_index(key) else {
            return false;
        };

        let trap = &mut self.key_traps[index];

        if trap.target.is_none() || trap.mode == KeyMode::Off {
            return false;
        }

        trap.pending = true;

        true
    }

    pub(super) fn poll_key_traps(&mut self) -> Result<(), String> {
        if self.error_frame.is_some() {
            return Ok(());
        }

        let enabled = self.key_traps
            .iter()
            .any(|trap| { trap.target.is_some() && trap.mode != KeyMode::Off });

        if !enabled || (self.graphics.is_none() && !io::stdin().is_terminal()) {
            return Ok(());
        }

        // 키보드 이벤트 확인
        for _ in 0..32 {
            let Some(key) = self.read_terminal_key(false)? else {
                break;
            };

            if !self.record_key_trap(&key) {
                self.key_queue.push_back(key);
            }
        }

        // 실행 가능한 이벤트 찾기
        for index in 0..self.key_traps.len() {
            let trap = self.key_traps[index];

            if trap.mode != KeyMode::On || !trap.pending || trap.active {
                continue;
            }

            if let Some(target) = trap.target {
                let return_ip = self.ip;

                self.jump(target)?;

                self.return_stack.push(ReturnFrame {
                    ip: return_ip,
                    key: Some(index),
                });

                self.key_traps[index].pending = false;
                self.key_traps[index].active = true;

                break;
            }
        }

        Ok(())
    }

    pub(super) fn next_input_key(&mut self, blocking: bool) -> Result<Option<KeyEvent>, String> {
        if let Some(key) = self.key_queue.pop_front() {
            return Ok(Some(key));
        }

        loop {
            let Some(key) = self.read_terminal_key(blocking)? else {
                return Ok(None);
            };

            if !self.record_key_trap(&key) {
                return Ok(Some(key));
            }
        }
    }

    pub(super) fn scan_code(code: KeyCode) -> Option<u8> {
        match code {
            KeyCode::Esc => Some(0x01),
            KeyCode::Backspace => Some(0x0e),
            KeyCode::Tab => Some(0x0f),
            KeyCode::Enter => Some(0x1c),

            KeyCode::Char(' ') => Some(0x39),

            KeyCode::Home => Some(0x47),
            KeyCode::PageUp => Some(0x49),
            KeyCode::End => Some(0x4f),
            KeyCode::PageDown => Some(0x51),
            KeyCode::Delete => Some(0x53),

            KeyCode::Char(c) => {
                let c = c.to_ascii_lowercase();

                if c.is_ascii_lowercase() {
                    const SCANS: [u8; 26] = [
                        0x1e, 0x30, 0x2e, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26,
                        0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1f, 0x14, 0x16, 0x2f, 0x11, 0x2d,
                        0x15, 0x2c,
                    ];

                    Some(SCANS[((c as u8) - b'a') as usize])
                } else if c == '0' {
                    Some(0x0b)
                } else if ('1'..='9').contains(&c) {
                    Some((c as u8) - b'1' + 2)
                } else {
                    None
                }
            }

            _ => None,
        }
    }
}
