use crate::value::Value;

use rusqlite::{
    params_from_iter,
    types::{Value as SqlValue, ValueRef},
    Connection,
};

use std::{mem::size_of, time::Duration};

const MAX_ROWS: usize = 10_000;
const MAX_COLUMNS: usize = 128;
const MAX_RESULT_BYTES: usize = 16 * 1024 * 1024;

const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

#[derive(Debug, Clone)]
pub(crate) enum DbCell {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
}

impl DbCell {
    pub(crate) fn to_value(&self) -> Value {
        match self {
            Self::Null => Value::Text(String::new()),

            Self::Integer(number) => {
                if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(number) {
                    Value::Number(*number as f64)
                } else {
                    // 정밀도 손실 방지
                    Value::Text(number.to_string())
                }
            }

            Self::Real(number) => Value::Number(*number),

            Self::Text(text) => Value::Text(text.clone()),
        }
    }

    #[cfg(windows)]
    pub(crate) fn display(&self) -> String {
        match self {
            Self::Null => String::new(),

            Self::Integer(number) => number.to_string(),

            Self::Real(number) => number.to_string(),

            Self::Text(text) => text.clone(),
        }
    }
}

pub(crate) struct QueryResult {
    pub(crate) columns: Vec<String>,

    pub(crate) rows: Vec<Vec<DbCell>>,
}

impl QueryResult {
    pub(crate) fn cell(&self, row: usize, column: usize) -> Result<&DbCell, String> {
        self.rows
            .get(row)
            .and_then(|row| row.get(column))
            .ok_or_else(|| "Database cell out of range".into())
    }
}

#[derive(Default)]
pub(crate) struct DbRuntime {
    connection: Option<Connection>,

    result: Option<QueryResult>,

    affected_rows: usize,
}

fn sql_error(error: rusqlite::Error) -> String {
    format!("SQLite: {error}")
}

// BASIC Value -> SQLite Value
fn sql_parameter(value: Value) -> Result<SqlValue, String> {
    match value {
        Value::Number(number) => {
            if !number.is_finite() {
                return Err("Invalid SQL number".into());
            }

            if number.fract() == 0.0
                && number >= -(MAX_SAFE_INTEGER as f64)
                && number <= (MAX_SAFE_INTEGER as f64)
            {
                Ok(SqlValue::Integer(number as i64))
            } else {
                Ok(SqlValue::Real(number))
            }
        }

        Value::Text(text) => Ok(SqlValue::Text(text)),

        Value::Boolean(value) => Ok(SqlValue::Integer(if value { 1 } else { 0 })),

        _ => Err("Unsupported SQL parameter type".into()),
    }
}

fn sql_parameters(args: Vec<Value>) -> Result<Vec<SqlValue>, String> {
    args.into_iter().map(sql_parameter).collect()
}

impl DbRuntime {
    fn connection(&self) -> Result<&Connection, String> {
        self.connection
            .as_ref()
            .ok_or_else(|| "Database is not open".into())
    }

    pub(crate) fn open(&mut self, path: &str) -> Result<(), String> {
        if self.connection.is_some() {
            return Err("Database is already open".into());
        }

        if path.is_empty() || path.contains('\0') {
            return Err("Invalid database path".into());
        }

        let connection = Connection::open(path).map_err(sql_error)?;

        connection
            .busy_timeout(Duration::from_secs(3))
            .map_err(sql_error)?;

        // Foreign Key 검사 활성화
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(sql_error)?;

        self.connection = Some(connection);

        self.result = None;

        self.affected_rows = 0;

        Ok(())
    }

    pub(crate) fn close(&mut self) -> Result<(), String> {
        if let Some(connection) = &self.connection {
            if !connection.is_autocommit() {
                return Err("Commit or rollback the transaction before closing".into());
            }
        }

        self.shutdown();

        Ok(())
    }

    pub(crate) fn shutdown(&mut self) {
        self.result = None;

        self.connection = None;

        self.affected_rows = 0;
    }

    pub(crate) fn execute(&mut self, sql: &str, args: Vec<Value>) -> Result<(), String> {
        let params = sql_parameters(args)?;

        let affected = self
            .connection()?
            .execute(sql, params_from_iter(params.iter()))
            .map_err(sql_error)?;

        self.affected_rows = affected;

        Ok(())
    }

    pub(crate) fn affected_rows(&self) -> Result<usize, String> {
        self.connection()?;

        Ok(self.affected_rows)
    }

    pub(crate) fn query(&mut self, sql: &str, args: Vec<Value>) -> Result<(), String> {
        let params = sql_parameters(args)?;

        let result = {
            let connection = self.connection()?;

            let mut statement = connection.prepare(sql).map_err(sql_error)?;

            if !statement.readonly() {
                return Err("Use DBEXECUTE for database changes".into());
            }

            let column_count = statement.column_count();

            if column_count == 0 {
                return Err("Query does not return columns".into());
            }

            if column_count > MAX_COLUMNS {
                return Err("Too many query columns".into());
            }

            let columns = statement
                .column_names()
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<String>>();

            let mut sql_rows = statement
                .query(params_from_iter(params.iter()))
                .map_err(sql_error)?;

            let mut rows = Vec::new();

            let mut used_bytes = 0usize;

            while let Some(row) = sql_rows.next().map_err(sql_error)? {
                if rows.len() >= MAX_ROWS {
                    return Err("Query result exceeds 10000 rows".into());
                }

                let mut values = Vec::with_capacity(column_count);

                for index in 0..column_count {
                    let raw = row.get_ref(index).map_err(sql_error)?;

                    let text_bytes = match raw {
                        ValueRef::Text(bytes) => bytes.len(),

                        _ => 0,
                    };

                    used_bytes = used_bytes
                        .checked_add(size_of::<DbCell>())
                        .and_then(|size| size.checked_add(text_bytes))
                        .ok_or("Query result too large")?;

                    if used_bytes > MAX_RESULT_BYTES {
                        return Err("Query result exceeds memory limit".into());
                    }

                    let value = match raw {
                        ValueRef::Null => DbCell::Null,

                        ValueRef::Integer(number) => DbCell::Integer(number),

                        ValueRef::Real(number) => {
                            if !number.is_finite() {
                                return Err("Invalid database number".into());
                            }

                            DbCell::Real(number)
                        }

                        ValueRef::Text(bytes) => {
                            let text =
                                std::str::from_utf8(bytes).map_err(|_| "Invalid database text")?;

                            DbCell::Text(text.to_string())
                        }

                        ValueRef::Blob(_) => {
                            return Err("BLOB values are not supported".into());
                        }
                    };

                    values.push(value);
                }

                rows.push(values);
            }

            QueryResult { columns, rows }
        };

        // 성공한 경우에만 이전 조회 결과 교체
        self.result = Some(result);

        Ok(())
    }

    pub(crate) fn result(&self) -> Result<&QueryResult, String> {
        self.connection()?;

        self.result
            .as_ref()
            .ok_or_else(|| "No database query result".into())
    }

    pub(crate) fn begin(&mut self) -> Result<(), String> {
        let connection = self.connection()?;

        if !connection.is_autocommit() {
            return Err("Transaction is already active".into());
        }

        connection
            .execute_batch("BEGIN IMMEDIATE")
            .map_err(sql_error)?;

        Ok(())
    }

    pub(crate) fn commit(&mut self) -> Result<(), String> {
        let connection = self.connection()?;

        if connection.is_autocommit() {
            return Err("No active transaction".into());
        }

        connection.execute_batch("COMMIT").map_err(sql_error)?;

        Ok(())
    }

    pub(crate) fn rollback(&mut self) -> Result<(), String> {
        let connection = self.connection()?;

        if connection.is_autocommit() {
            return Err("No active transaction".into());
        }

        connection.execute_batch("ROLLBACK").map_err(sql_error)?;

        Ok(())
    }
}
