use super::{Compiler, Op, Token};

pub(super) fn statement_spec(name: &str) -> Option<(Op, usize)> {
    Some(match name {
        "GUIWINDOWOPEN" => (Op::GuiWindowOpen, 4),
        "GUIWINDOWSELECT" => (Op::GuiWindowSelect, 1),
        "GUIWINDOWCLOSE" => (Op::GuiWindowClose, 1),
        "GUIWINDOWCLOSEALL" => (Op::GuiWindowCloseAll, 0),
        "GUIWINDOWSETTITLE" => (Op::GuiWindowSetTitle, 2),
        "GUIWINDOWMOVE" => (Op::GuiWindowMove, 5),
        "GUIWINDOWVISIBLE" => (Op::GuiWindowVisible, 2),

        _ => return None,
    })
}

pub(super) fn expression_spec(name: &str) -> Option<(Op, usize)> {
    Some(match name {
        "GUIWINDOWISOPEN" => (Op::GuiWindowIsOpen, 1),
        "GUICURRENTWINDOW" => (Op::GuiCurrentWindow, 0),
        "GUIWINDOWCOUNT" => (Op::GuiWindowCount, 0),

        "GUIEVENTWINDOW" => (Op::GuiEventWindow, 0),
        "GUIEVENTCONTROL" => (Op::GuiEventControl, 0),

        "GUIWINDOWFOCUS" => (Op::GuiWindowFocus, 1),

        _ => return None,
    })
}

pub(super) fn is_reserved(name: &str) -> bool {
    statement_spec(name).is_some() || expression_spec(name).is_some()
}

impl Compiler {
    pub(super) fn compile_window_call(&mut self, spec: (Op, usize)) -> Result<(), String> {
        let (opcode, argc) = spec;

        self.expect(Token::LParen)?;

        for i in 0..argc {
            if i != 0 {
                self.expect(Token::Comma)?;
            }

            self.expression(1)?;
        }

        self.expect(Token::RParen)?;

        self.emit(opcode);

        Ok(())
    }
}
