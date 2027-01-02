use std::io::{BufRead, Write};

use crate::{
    compiler::compile_legacy,
    vm::{Vm, VmStatus},
};

use super::arguments::{parse_range, parse_renum_args};
use super::Editor;

pub(super) struct Session {
    editor: Editor,
    suspended: Option<Vm>,
    trace_enabled: bool,
    exit_requested: bool,
    dump: bool,
}

impl Session {
    pub(super) fn new(dump: bool) -> Self {
        Self {
            editor: Editor::default(),
            suspended: None,
            trace_enabled: false,
            exit_requested: false,
            dump,
        }
    }

    pub(super) fn insert_line(&mut self, number: u32, args: &str) {
        self.editor.insert(number, args);
        self.suspended = None;
    }

    pub(super) fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    pub(super) fn execute(
        &mut self,
        command: &str,
        args: &str,
        input: &mut impl BufRead,
        out: &mut impl Write,
    ) -> Result<(), String> {
        match command {
            "CLS" => {
                write!(out, "\x1b[2J\x1b[H").map_err(|e| e.to_string())?;

                out.flush().map_err(|e| e.to_string())?;
            }
            "DELETE" => {
                let (start, end) = parse_range(args)?;
                self.editor.delete(start, end);
                self.suspended = None;
            }

            "LIST" => {
                let (start, end) = if args.is_empty() {
                    (0, u32::MAX)
                } else {
                    parse_range(args)?
                };

                for (line, code) in self.editor.lines.range(start..=end) {
                    writeln!(out, "{line} {code}").map_err(|e| e.to_string())?;
                }
            }

            "RUN" => {
                self.suspended = None;

                let source = self.editor.source();
                let chunk = compile_legacy(&source)?;

                if self.dump {
                    eprint!("{}", chunk.disassemble()?);
                }

                let mut vm = Vm::new(&chunk);

                vm.set_trace(self.trace_enabled);

                self.run_vm(vm, input, out)?;
            }

            "CONT" => {
                let vm = self.suspended.take().ok_or("Can't continue")?;

                self.run_vm(vm, input, out)?;
            }

            "NEW" => {
                self.editor.lines.clear();
                self.suspended = None;
                self.trace_enabled = false;
            }

            "RENUM" => {
                let (new_start, old_start, step) = parse_renum_args(args)?;

                self.editor.renum(new_start, old_start, step)?;
                self.suspended = None;
            }

            "TRON" => {
                self.trace_enabled = true;

                if let Some(vm) = self.suspended.as_mut() {
                    vm.set_trace(true);
                }
            }

            "TROFF" => {
                self.trace_enabled = false;

                if let Some(vm) = self.suspended.as_mut() {
                    vm.set_trace(false);
                }
            }

            _ => {
                return Err("unknown command".into());
            }
        }

        Ok(())
    }

    fn run_vm(
        &mut self,
        mut vm: Vm,
        input: &mut impl BufRead,
        out: &mut impl Write,
    ) -> Result<(), String> {
        let result = vm.run_until_stop(input, out);

        self.trace_enabled = vm.trace_enabled();

        let status = result?;

        if status == VmStatus::SystemExit {
            self.exit_requested = true;
        }

        if status == VmStatus::Stopped {
            self.suspended = Some(vm);
        }

        Ok(())
    }
}
