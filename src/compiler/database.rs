use super::{Compiler, Op, Token};

#[derive(Clone, Copy)]
pub(super) struct DbCallSpec {
    opcode: Op,

    min_args: u32,

    max_args: u32,
}

fn spec(opcode: Op, min_args: u32, max_args: u32) -> DbCallSpec {
    DbCallSpec {
        opcode,
        min_args,
        max_args,
    }
}

pub(super) fn statement_spec(name: &str) -> Option<DbCallSpec> {
    let result = match name {
        "DBOPEN" => spec(Op::DbOpen, 1, 1),
        "DBCLOSE" => spec(Op::DbClose, 0, 0),
        "DBEXECUTE" => spec(Op::DbExecute, 1, 129),
        "DBQUERY" => spec(Op::DbQuery, 1, 129),
        "DBBEGIN" => spec(Op::DbBegin, 0, 0),
        "DBCOMMIT" => spec(Op::DbCommit, 0, 0),
        "DBROLLBACK" => spec(Op::DbRollback, 0, 0),
        "DBGRIDQUERY" => spec(Op::DbGridQuery, 2, 130),

        _ => {
            return None;
        }
    };

    Some(result)
}

pub(super) fn expression_spec(name: &str) -> Option<DbCallSpec> {
    let result = match name {
        "DBROWCOUNT" => spec(Op::DbRowCount, 0, 0),
        "DBCOLUMNCOUNT" => spec(Op::DbColumnCount, 0, 0),
        "DBCOLUMNNAME" => spec(Op::DbColumnName, 1, 1),
        "DBGET" => spec(Op::DbGet, 2, 2),
        "DBISNULL" => spec(Op::DbIsNull, 2, 2),
        "DBAFFECTEDROWS" => spec(Op::DbAffectedRows, 0, 0),
        _ => {
            return None;
        }
    };

    Some(result)
}

pub(super) fn is_reserved(name: &str) -> bool {
    statement_spec(name).is_some() || expression_spec(name).is_some()
}

impl Compiler {
    pub(super) fn compile_db_call(&mut self, call: DbCallSpec) -> Result<(), String> {
        self.expect(Token::LParen)?;

        let mut argc = 0u32;

        if self.peek() != &Token::RParen {
            loop {
                if argc >= call.max_args {
                    return Err("Too many database arguments".into());
                }

                self.expression(1)?;

                argc += 1;

                if self.peek() != &Token::Comma {
                    break;
                }

                self.advance();
            }
        }

        self.expect(Token::RParen)?;

        if argc < call.min_args {
            return Err(format!(
                "Expected at least {} database arguments",
                call.min_args
            ));
        }

        if call.opcode.has_operand() {
            self.emit_arg(call.opcode, argc);
        } else {
            self.emit(call.opcode);
        }

        Ok(())
    }
}
