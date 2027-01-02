use super::{Op, Value, Vm, VmStatus};

use crate::database::DbCell;

fn database_index(number: f64) -> Result<usize, String> {
    if !number.is_finite() || number.fract() != 0.0 || !(0.0..=32767.0).contains(&number) {
        return Err("Invalid database index".into());
    }

    Ok(number as usize)
}

fn text_argument(value: Value) -> Result<String, String> {
    match value {
        Value::Text(text) => Ok(text),

        _ => Err("Expected SQL string".into()),
    }
}

impl Vm {
    fn take_db_args(&mut self, argc: usize, minimum: usize) -> Result<Vec<Value>, String> {
        if argc < minimum || argc > 130 {
            return Err("Invalid database argument count".into());
        }

        let base = self
            .stack
            .len()
            .checked_sub(argc)
            .ok_or("Database stack underflow")?;

        Ok(self.stack.split_off(base))
    }

    pub(super) fn execute_database(&mut self, opcode: Op) -> Result<VmStatus, String> {
        use Op::*;

        if self.active_task != 0 {
            return Err("Database operations must run in the main task".into());
        }

        match opcode {
            DbOpen => {
                let path = self.pop_text()?;

                self.db.open(&path)?;
            }

            DbClose => {
                self.db.close()?;
            }

            DbExecute | DbQuery => {
                let argc = self.arg()?;

                let mut args = self.take_db_args(argc, 1)?.into_iter();

                let sql = text_argument(args.next().ok_or("Missing SQL")?)?;

                let params = args.collect::<Vec<Value>>();

                if opcode == DbExecute {
                    self.db.execute(&sql, params)?;
                } else {
                    self.db.query(&sql, params)?;
                }
            }

            DbRowCount => {
                let count = self.db.result()?.rows.len();

                self.stack.push(Value::Number(count as f64));
            }

            DbColumnCount => {
                let count = self.db.result()?.columns.len();

                self.stack.push(Value::Number(count as f64));
            }

            DbColumnName => {
                let column = database_index(self.pop_number()?)?;

                let name = self
                    .db
                    .result()?
                    .columns
                    .get(column)
                    .cloned()
                    .ok_or("Invalid database column")?;

                self.stack.push(Value::Text(name));
            }

            DbGet | DbIsNull => {
                let column = database_index(self.pop_number()?)?;

                let row = database_index(self.pop_number()?)?;

                let cell = self.db.result()?.cell(row, column)?;

                let value = if opcode == DbGet {
                    cell.to_value()
                } else {
                    Value::Boolean(matches!(cell, DbCell::Null))
                };

                self.stack.push(value);
            }

            DbAffectedRows => {
                let count = self.db.affected_rows()?;

                self.stack.push(Value::Number(count as f64));
            }

            DbBegin => {
                self.db.begin()?;
            }

            DbCommit => {
                self.db.commit()?;
            }

            DbRollback => {
                self.db.rollback()?;
            }

            DbGridQuery => {
                let argc = self.arg()?;

                let args = self.take_db_args(argc, 2)?;

                self.execute_grid_query(args)?;
            }

            _ => {
                unreachable!("Invalid database opcode");
            }
        }

        Ok(VmStatus::Running)
    }

    #[cfg(windows)]
    fn execute_grid_query(&mut self, args: Vec<Value>) -> Result<(), String> {
        let mut args = args.into_iter();

        let grid_id = match args.next() {
            Some(Value::Number(number)) => {
                let id = database_index(number)?;

                if id == 0 {
                    return Err("Invalid DataGrid ID".into());
                }

                id as u16
            }

            _ => {
                return Err("Expected DataGrid ID".into());
            }
        };

        let sql = text_argument(args.next().ok_or("Missing SQL")?)?;

        let params = args.collect::<Vec<Value>>();

        self.db.query(&sql, params)?;

        let result = self.db.result()?;

        let rows = result
            .rows
            .iter()
            .map(|row| row.iter().map(DbCell::display).collect::<Vec<String>>())
            .collect::<Vec<Vec<String>>>();

        self.gui.grid_load_data(grid_id, &result.columns, &rows)?;

        Ok(())
    }

    #[cfg(not(windows))]
    fn execute_grid_query(&mut self, _args: Vec<Value>) -> Result<(), String> {
        Err("DataGrid requires Windows".into())
    }
}
