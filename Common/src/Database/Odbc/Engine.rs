pub mod OdbcQueryFacotry {
    extern crate odbc;
    use crate::Database::Odbc::{Extract, OdbcSupportedType};
    use odbc::*;
    use std::error::Error;

    fn bindParameter<'c, T>(
        sql: &str,
        parameter_index: u16,
        value: &'c T,
    ) -> anyhow::Result<String, Box<dyn Error>>
    where
        T: OdbcType<'c>,
        T: ?Sized,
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
                    std::ffi::CString::from_raw(value.value_ptr() as *mut i8)
                        .to_string_lossy()
                        .to_string()
                };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("'{}'", data));
            }
            ffi::SqlDataType::SQL_DATE
            | ffi::SqlDataType::SQL_TIME
            | ffi::SqlDataType::SQL_TIMESTAMP => {
                let ref data = unsafe {
                    std::ffi::CString::from_raw(value.value_ptr() as *mut i8)
                        .to_string_lossy()
                        .to_string()
                };
                newSql = newSql.replace(&format!("@p{}", parameter_index), &format!("'{}'", data));
            }
            _ => unimplemented!(),
        }

        Ok(newSql)
    }

    pub fn LoadData<T, AC>(
        sql: &str,
        params: &[&(impl OdbcType<'static> + Clone + 'static)],
        connector: &Connection<'_, AC>,
    ) -> anyhow::Result<Vec<T>, Box<dyn Error>>
    where
        T: OdbcSupportedType,
        AC: odbc_safe::AutocommitMode,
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

                        None => break,
                    }
                }

                boxed.close_cursor()?;
            }
            NoData(_) => println!("Query executed, no data returned"),
        }

        Ok(results)
    }
}
