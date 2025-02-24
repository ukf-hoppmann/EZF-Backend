pub mod QueryFactory {
    use std::collections::HashMap;

    use diesel::sql_query;
    use diesel::MysqlConnection;
    use diesel::QueryableByName;
    use diesel::RunQueryDsl;
    use strfmt::strfmt;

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

    pub(crate) fn LoadData<'query, T>(
        resourceOption: Option<&String>,
        sqlWhereclauseOption: Option<&String>,
        sqlLimitOption: Option<&String>,
        connector: &mut MysqlConnection,
    ) -> anyhow::Result<Vec<T>, diesel::result::Error>
    where
        T: QueryableByName<diesel::mysql::Mysql> + 'static,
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

            let results = sql_query(queryTemplate).load::<T>(connector);
            if let Ok(pizdDta) = results {
                return Ok(pizdDta);
            } else {
                return Err(results.err().unwrap());
            }
        }

        Err(diesel::result::Error::NotFound)
    }
}
