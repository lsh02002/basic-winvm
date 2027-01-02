// Numbered BASIC compilation and jump/error-handler fixups.
use super::{scan_legacy, BTreeMap, Chunk, Compiler, Fixup, Op, Token};

pub fn compile_legacy(source: &str) -> Result<Chunk, String> {
    // Classic BASIC runs in numeric line order, not physical file order.
    let mut program = BTreeMap::new();

    for (physical, raw) in source.lines().enumerate() {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let digits = raw.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 {
            return Err(format!(
                "source line {}: expected BASIC line number",
                physical + 1
            ));
        }
        if raw
            .as_bytes()
            .get(digits)
            .is_some_and(|b| !b.is_ascii_whitespace())
        {
            return Err(format!(
                "source line {}: expected space after line number",
                physical + 1
            ));
        }
        let label = raw[..digits]
            .parse::<u32>()
            .map_err(|_| format!("source line {}: invalid BASIC line number", physical + 1))?;
        if program.insert(label, raw[digits..].trim()).is_some() {
            return Err(format!("duplicate BASIC line {label}"));
        }
    }

    let mut compiler = Compiler::default();

    compiler.chunk.source_lines = program
        .iter()
        .map(|(&line, &stmt)| (line, stmt.to_string()))
        .collect();

    for (line, stmt) in program {
        compiler.line = line;
        let address = compiler.address()?;
        compiler.labels.insert(line, address);
        // BASIC 행 번호에 해당하는 DATA 시작 위치
        compiler.data_labels.insert(line, compiler.chunk.data.len());
        compiler.tokens = scan_legacy(stmt).map_err(|e| format!("line {line}: {e}"))?;
        compiler.pos = 0;
        compiler
            .compile_line()
            .map_err(|e| format!("line {line}: {e}"))?;
    }

    if !compiler.for_loops.is_empty() {
        return Err("FOR without NEXT".into());
    }

    if let Some(info) = compiler.while_loops.last() {
        return Err(format!("line {}: WHILE without WEND", info.line));
    }

    // Empty programs, comment-only tail lines, and fallthrough stop here.
    compiler.emit(Op::Halt);

    for fix in &compiler.fixups {
        let address = *compiler
            .labels
            .get(&fix.target)
            .ok_or_else(|| format!("line {}: undefined target {}", fix.line, fix.target))?;
        compiler.chunk.patch(fix.operand, address);
    }

    compiler.chunk.line_addresses = compiler.labels.clone();
    compiler.chunk.statements.sort_by_key(|s| s.start);

    for fix in &compiler.restore_fixups {
        let index = *compiler
            .data_labels
            .get(&fix.target)
            .ok_or_else(|| format!("line {}: undefined RESTORE target {}", fix.line, fix.target))?;

        let index = u32::try_from(index).map_err(|_| "too many DATA entries")?;

        compiler.chunk.patch(fix.operand, index);
    }

    Ok(compiler.chunk)
}

impl Compiler {
    pub(super) fn target(&mut self) -> Result<u32, String> {
        match self.advance() {
            Token::Number(n) if n.fract() == 0.0 && n >= 0.0 && n <= (u32::MAX as f64) => {
                Ok(n as u32)
            }
            other => Err(format!("expected integer line number, got {other:?}")),
        }
    }

    pub(super) fn jump_to_line(&mut self, target: u32) {
        self.emit_line_target(Op::Jump, target);
    }

    pub(super) fn on_statement(&mut self) -> Result<(), String> {
        if self.peek() == &Token::Key {
            self.advance();

            self.key_number_expr()?;
            self.expect(Token::Gosub)?;

            let target = self.target()?;

            if target == 0 {
                self.emit(Op::ClearKeyHandler);
            } else {
                self.emit_line_target(Op::OnKeyGosub, target);
            }

            return Ok(());
        }

        if self.peek() == &Token::Error {
            self.advance();
            self.expect(Token::Goto)?;

            let target = self.target()?;

            if target == 0 {
                self.emit(Op::ClearErrorHandler);
            } else {
                self.emit_line_target(Op::SetErrorHandler, target);
            }

            return Ok(());
        }

        // ON expression GOTO
        self.expression(1)?;

        let op = match self.advance() {
            Token::Goto => Op::OnGoto,
            Token::Gosub => Op::OnGosub,

            other => {
                return Err(format!("expected GOTO or GOSUB, got {other:?}"));
            }
        };

        let mut targets = Vec::new();

        loop {
            targets.push(self.target()?);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        if targets.len() > 255 {
            return Err("too many ON GOTO targets".into());
        }

        let index =
            u32::try_from(self.chunk.on_tables.len()).map_err(|_| "too many jump tables")?;

        self.chunk.on_tables.push((self.line, targets));

        self.emit_arg(op, index);

        Ok(())
    }

    pub(super) fn emit_line_target(&mut self, op: Op, target: u32) {
        let operand = self.emit_arg(op, 0);

        self.fixups.push(Fixup {
            operand,
            target,
            line: self.line,
        });
    }

    pub(super) fn resume_statement(&mut self) -> Result<(), String> {
        match self.peek().clone() {
            Token::Eof | Token::Colon | Token::Else => {
                self.emit(Op::Resume);
            }

            Token::Next => {
                self.advance();
                self.emit(Op::ResumeNext);
            }

            Token::Number(_) => {
                let target = self.target()?;

                if target == 0 {
                    self.emit(Op::Resume);
                } else {
                    self.emit_line_target(Op::ResumeAt, target);
                }
            }

            other => {
                return Err(format!("invalid RESUME target: {other:?}"));
            }
        }

        Ok(())
    }
}
