pub mod QueryFactory {
    use sqlx::prelude::FromRow;
    use std::collections::HashMap;
    use strfmt::strfmt;
    use welds_connections::mysql::MysqlClient;

    const SQL_VALUE_PLACEHOLDER: &'static str = "parameter";
    const LIMIT_PLACEHOLDER: &'static str = "OPTIONAL_LIMIT";
    const WHERECLAUSE_PLACEHOLDER: &'static str = "OPTIONAL_WHERECLAUSE";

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
        resourceOption: Option<&String>,
        sqlWhereclauseOption: Option<&String>,
        sqlLimitOption: Option<&String>,
        connector: &mut MysqlClient,
    ) -> anyhow::Result<Vec<T>, welds_connections::Error>
    where
        T: for<'r> FromRow<'r, sqlx::mysql::MySqlRow> + Unpin + Send + Sync,
    {
        if let Some(resource) = resourceOption {
            let mut whereClause = String::default();
            let mut limitation = String::default();

            if let Some(sqlWhereclause) = sqlWhereclauseOption {
                whereClause = sqlWhereclause.to_string();
            }

            if let Some(sqlLimitClause) = sqlLimitOption {
                limitation = sqlLimitClause.to_string();
            }

            let mut vars = HashMap::default();
            vars.insert(WHERECLAUSE_PLACEHOLDER.to_string(), whereClause);
            vars.insert(LIMIT_PLACEHOLDER.to_string(), limitation);
            let queryTemplate = strfmt(resource, &vars).unwrap();

            let connector = connector.as_sqlx_pool();
            let results = sqlx::query_as::<_, T>(&queryTemplate)
                .fetch_all(connector)
                .await;
            if let Ok(pizData) = results {
                return Ok(pizData);
            } else {
                return Err(results.err().unwrap().into());
            }
        }

        Err(welds_connections::Error::RowNowFound)
    }
}
