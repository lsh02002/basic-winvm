use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use minifb::{Key, KeyRepeat};

use super::Graphics;

impl Graphics {
    fn convert_key(&self, key: Key) -> Option<KeyEvent> {
        let shift =
            self.window.is_key_down(Key::LeftShift) || self.window.is_key_down(Key::RightShift);

        let ctrl =
            self.window.is_key_down(Key::LeftCtrl) || self.window.is_key_down(Key::RightCtrl);

        let mut modifiers = KeyModifiers::NONE;

        if shift {
            modifiers |= KeyModifiers::SHIFT;
        }

        if ctrl {
            modifiers |= KeyModifiers::CONTROL;
        }

        let n = key as usize;

        // 영문자
        let code = if (Key::A as usize..=Key::Z as usize).contains(&n) {
            let base = if shift { b'A' } else { b'a' };

            KeyCode::Char((base + ((n - (Key::A as usize)) as u8)) as char)

            // 숫자
        } else if (Key::Key0 as usize..=Key::Key9 as usize).contains(&n) {
            let digit = n - (Key::Key0 as usize);

            let ch = if shift {
                b")!@#$%^&*("[digit]
            } else {
                b'0' + (digit as u8)
            };

            KeyCode::Char(ch as char)

            // F1~F10
        } else if (Key::F1 as usize..=Key::F10 as usize).contains(&n) {
            KeyCode::F((n - (Key::F1 as usize) + 1) as u8)
        } else {
            match key {
                Key::Up => KeyCode::Up,
                Key::Down => KeyCode::Down,
                Key::Left => KeyCode::Left,
                Key::Right => KeyCode::Right,

                Key::Enter => KeyCode::Enter,
                Key::Escape => KeyCode::Esc,
                Key::Backspace => KeyCode::Backspace,
                Key::Tab => KeyCode::Tab,

                Key::Space => KeyCode::Char(' '),

                Key::Minus => KeyCode::Char(if shift { '_' } else { '-' }),

                Key::Equal => KeyCode::Char(if shift { '+' } else { '=' }),

                Key::Comma => KeyCode::Char(if shift { '<' } else { ',' }),

                Key::Period => KeyCode::Char(if shift { '>' } else { '.' }),

                Key::Slash => KeyCode::Char(if shift { '?' } else { '/' }),

                Key::Semicolon => KeyCode::Char(if shift { ':' } else { ';' }),

                Key::Apostrophe => KeyCode::Char(if shift { '"' } else { '\'' }),

                Key::LeftBracket => KeyCode::Char(if shift { '{' } else { '[' }),

                Key::RightBracket => KeyCode::Char(if shift { '}' } else { ']' }),

                Key::Backslash => KeyCode::Char(if shift { '|' } else { '\\' }),

                Key::Backquote => KeyCode::Char(if shift { '~' } else { '`' }),

                Key::Delete => KeyCode::Delete,
                Key::Home => KeyCode::Home,
                Key::End => KeyCode::End,
                Key::PageUp => KeyCode::PageUp,
                Key::PageDown => KeyCode::PageDown,

                _ => {
                    return None;
                }
            }
        };

        Some(KeyEvent::new(code, modifiers))
    }

    pub(super) fn collect_keys(&mut self) {
        let keys = self.window.get_keys_pressed(KeyRepeat::Yes);

        for key in keys {
            if let Some(event) = self.convert_key(key) {
                if self.key_events.len() >= 256 {
                    self.key_events.pop_front();
                }

                self.key_events.push_back(event);
            }
        }
    }

    pub fn pop_key(&mut self) -> Option<KeyEvent> {
        self.key_events.pop_front()
    }
}
