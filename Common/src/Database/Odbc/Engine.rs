//! This module provides ODBC query factory functions for executing SQL queries and commands
//! with parameter binding support. It is enabled with the `db_odbc` feature.
//!
//! # Functions
//!
//! - `bindParameter`: Binds a parameter value to a SQL statement by replacing parameter placeholders
//!   (e.g., `@p1`, `@p2`) with the actual value, handling various ODBC-supported data types.
//! - `LoadData`: Executes a parameterized SQL query and loads the result set into a vector of the
//!   specified type, using the provided ODBC connection.
//! - `Execute`: Executes a parameterized SQL command (such as INSERT, UPDATE, DELETE) and returns
//!   the number of affected rows, using the provided ODBC connection.
//!
//! # Type Parameters
//!
//! - `T`: The type of data to extract from the result set, must implement `OdbcSupportedType`.
//! - `AC`: The autocommit mode for the ODBC connection, must implement `AutocommitMode`.
//!
//! # Parameters
//!
//! - `sql`: The SQL statement with parameter placeholders (e.g., `@p1`, `@p2`).
//! - `params`: A slice of references to values implementing `OdbcType`, to be bound to the SQL statement.
//! - `connector`: A reference to an ODBC connection.
//!
//! # Errors
//!
//! All functions return a `Result` with an error type implementing `std::error::Error` if any step fails,
//! such as parameter binding, statement preparation, execution, or result extraction.
//!
//! # Safety
//!
//! This module uses `unsafe` code for casting and dereferencing pointers when extracting parameter values.
//! Care must be taken to ensure that the types and memory representations are correct.
//!
//! # Platform Support
//!
//! String extraction logic differs between macOS and Linux, using conditional compilation to handle
//! platform-specific pointer casting for string types.
#[cfg(feature = "db_odbc")]
pub(crate) mod OdbcQueryFacotry {
    extern crate odbc;
    use odbc::{ safe::AutocommitMode, * };
    use std::error::Error;
    use welds_connections::ExecuteResult;

    use crate::Database::Odbc::{ Extract, OdbcSupportedType };

    fn bindParameter<'c, T>(
        sql: &str,
        parameter_index: u16,
        value: &'c T
    )
        -> anyhow::Result<String, Box<dyn Error>>
        where T: OdbcType<'c>, T: ?Sized
    {
        let mut newSql = sql.to_string();
        let sqlType = T::sql_data_type();

        match sqlType {
            ffi::SqlDataType::SQL_EXT_BIT => {
                let data = unsafe { *value.value_ptr().cast::<bool>() };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("{}", data));
            }
            ffi::SqlDataType::SQL_INTEGER => {
                let data = unsafe { *value.value_ptr().cast::<i32>() };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("{}", data));
            }
            ffi::SqlDataType::SQL_SMALLINT => {
                let data = unsafe { *value.value_ptr().cast::<i16>() };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("{}", data));
            }
            ffi::SqlDataType::SQL_EXT_BIGINT => {
                let data = unsafe { *value.value_ptr().cast::<i64>() };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("{}", data));
            }
            ffi::SqlDataType::SQL_FLOAT | ffi::SqlDataType::SQL_DOUBLE => {
                let data = unsafe { *value.value_ptr().cast::<f64>() };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("{}", data));
            }
            ffi::SqlDataType::SQL_CHAR | ffi::SqlDataType::SQL_VARCHAR => {
                let ref data = unsafe {
                    // std::ffi::CString
                    //     ::from_raw(value.value_ptr() as *mut i8)
                    //     .to_string_lossy()
                    //     .to_string();
                    #[cfg(feature = "without_docker")]
                    {
                        std::ffi::CString
                            ::from_raw(value.value_ptr() as *mut i8)
                            .to_string_lossy()
                            .to_string()
                    }
                    #[cfg(feature = "docker")]
                    {
                        // Fallback for other platforms, assuming UTF-8 string
                        std::ffi::CString
                            ::from_raw(value.value_ptr() as *mut u8)
                            .to_string_lossy()
                            .to_string()
                    }
                };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("'{}'", data));
            }
            | ffi::SqlDataType::SQL_DATE
            | ffi::SqlDataType::SQL_TIME
            | ffi::SqlDataType::SQL_TIMESTAMP => {
                let ref data = unsafe {
                    // std::ffi::CString
                    //     ::from_raw(value.value_ptr() as *mut i8)
                    //     .to_string_lossy()
                    //     .to_string();
                    #[cfg(feature = "without_docker")]
                    {
                        std::ffi::CString
                            ::from_raw(value.value_ptr() as *mut i8)
                            .to_string_lossy()
                            .to_string()
                    }
                    #[cfg(feature = "docker")]
                    {
                        // Fallback for other platforms, assuming UTF-8 string
                        std::ffi::CString
                            ::from_raw(value.value_ptr() as *mut u8)
                            .to_string_lossy()
                            .to_string()
                    }
                };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("'{}'", data));
            }
            _ => unimplemented!(),
        }

        Ok(newSql)
    }

    pub(crate) fn LoadData<T, AC>(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &Connection<'_, AC>
    )
        -> anyhow::Result<Vec<T>, Box<dyn Error>>
        where T: OdbcSupportedType, AC: AutocommitMode
    {
        let mut newSql = String::default();
        for (i, param) in params.into_iter().enumerate() {
            let p = param.to_owned();
            newSql = bindParameter(sql, (i + 1) as u16, Box::leak(Box::new(p.to_owned())))?;
        }

        let stmt = Statement::with_parent(connector)?.prepare(&newSql)?;
        let binding = stmt.execute()?;

        let mut results = Vec::new();
        match Box::leak(Box::new(binding)) {
            Data(boxed) => {
                let cols = boxed.num_result_cols()?;
                loop {
                    match boxed.fetch()? {
                        Some(mut cursor) => {
                            let data = cursor.extract::<T>(cols)?;
                            results.push(data);
                        }

                        None => {
                            break;
                        }
                    }
                }

                boxed.close_cursor()?;
            }
            NoData(_) => println!("Query executed, no data returned"),
        }

        Ok(results)
    }

    pub(crate) fn Execute<AC>(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &Connection<'_, AC>
    ) -> anyhow::Result<ExecuteResult, Box<dyn Error>>
        where AC: AutocommitMode
    {
        let mut newSql = String::default();
        let mut result = ExecuteResult::new(0);

        for (i, param) in params.into_iter().enumerate() {
            let p = param.to_owned();
            newSql = bindParameter(sql, (i + 1) as u16, Box::leak(Box::new(p.to_owned())))?;
        }

        let stmt = Statement::with_parent(connector)?.prepare(&newSql)?;
        let binding = stmt.execute()?;
        match binding {
            Data(boxed) => {
                result = ExecuteResult::new(boxed.affected_row_count()? as u64);
            }
            NoData(_) => println!("Query executed, no data returned"),
        }

        Ok(result)
    }
}
