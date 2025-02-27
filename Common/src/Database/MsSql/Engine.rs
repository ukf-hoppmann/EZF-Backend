pub mod QueryFactory {
    use sqlx::FromRow;
    use std::collections::HashMap;
    use strfmt::strfmt;
    use welds::Client;
    use welds_connections::mssql::MssqlClient;

    const SQL_VALUE_PLACEHOLDER: &'static str = "parameter";

    pub fn BuildSqlExpression(
        resourceOption: Option<&String>,
        params: Vec<&str>,
    ) -> anyhow::Result<String, ()> {
        if let Some(resource) = resourceOption {
            let mut index: usize = 1;
            let mut vars = HashMap::default();
            for param in params.iter() {
                vars.insert(format!("{}{}", SQL_VALUE_PLACEHOLDER, index), *param);
                index += 1;
            }

            let queryTemplate = strfmt(resource, &vars).unwrap();
            return Ok(queryTemplate);
        }

        Err(())
    }

    pub(crate) async fn LoadData<T>(
        sqlquery: &str,
        params: &[&(dyn welds_connections::Param + Sync)],
        connector: &mut MssqlClient,
    ) -> anyhow::Result<Vec<T>, welds_connections::Error>
    where
        T: for<'r> FromRow<'r, sqlx::mysql::MySqlRow> + Unpin + Send + Sync,
    {
        let results = connector.fetch_rows(sqlquery, params).await;
        if let Ok(rows) = results {
            let result = rows
                .into_iter()
                .enumerate()
                .map(|row| {
                    T::from_row(&row.1.as_mysql_row().unwrap())
                        .map(|r| r)
                        .unwrap()
                })
                .collect();
            return Ok(result);
        } else {
            return Err(results.err().unwrap());
        }
    }
}
