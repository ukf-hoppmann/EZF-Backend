pub mod QueryFactory {
    use diesel::sql_query;
    use diesel::MysqlConnection;
    use diesel::QueryableByName;
    use diesel::RunQueryDsl;

    // diesel::table! {
    //     resultData(id) {
    //         id -> Integer,
    //         piz -> Nullable<Varchar>,
    //         conferencedate -> Nullable<Date>,
    //         consentdate -> Nullable<Date>,
    //         created -> Nullable<Datetime>,
    //         changed -> Nullable<Datetime>,
    //         consented -> Nullable<Bool>,
    //         deleted -> Nullable<Bool>,
    //     }
    // }

    // #[derive(Serialize, Deserialize, Queryable, QueryableByName, Debug, Clone)]
    // #[diesel(table_name = resultData)]
    // pub struct ResultData {
    //     pub piz: Option<String>,
    //     pub conferencedate: Option<NaiveDate>,
    //     pub consentdate: Option<NaiveDate>,
    //     pub created: Option<NaiveDateTime>,
    //     pub changed: Option<NaiveDateTime>,
    //     pub consented: Option<bool>,
    //     pub deleted: Option<bool>,
    // }

    //const SQL_VALUE_PLACEHOLDER: &'static str = "parameter";
    // const LIMIT_PLACEHOLDER: &'static str = "OPTIONAL_LIMIT";
    // const WHERECLAUSE_PLACEHOLDER: &'static str = "OPTIONAL_WHERECLAUSE";

    // pub fn BuildSqlExpression(
    //     sqlResource: &'static str,
    //     params: Vec<&str>,
    // ) -> anyhow::Result<String, ()> {
    //     let resourceOption = SqlScripts::SqlScriptAsset::get(sqlResource);
    //     if let Some(resourc) = resourceOption.as_ref() {
    //         let mut index: usize = 1;
    //         let expression = std::str::from_utf8(resourc.data.as_ref())
    //             .unwrap()
    //             .to_string();
    //         let mut vars: HashMap<String, _> = HashMap::new();
    //         for param in params.iter() {
    //             vars.insert(format!("{}{}", SQL_VALUE_PLACEHOLDER, index), *param);
    //             index += 1;
    //         }

    //         let queryTemplate = strfmt(expression.as_str(), &vars).unwrap();
    //         return Ok(queryTemplate);
    //     }

    //     Err(())
    // }

    pub fn LoadData<T>(
        //sqlResource: &'static str,
        sqlQuery: &'static str,
        // sqlWhereclauseOption: Option<&String>,
        // sqlLimitOption: Option<&String>,
        connector: &mut MysqlConnection,
    ) -> anyhow::Result<Vec<T>, diesel::result::Error>
    where
        T: QueryableByName<diesel::mysql::Mysql> + 'static,
    {
        //let resourceOption = SqlScripts::SqlScriptAsset::get(sqlResource);
        if !sqlQuery.is_empty() {
            // let mut whereClause = String::default();
            // let mut limitation = String::default();

            // if let Some(sqlWhereclause) = sqlWhereclauseOption {
            //     whereClause = sqlWhereclause.to_string();
            // }

            // if let Some(sqlLimitClause) = sqlLimitOption {
            //     limitation = sqlLimitClause.to_string();
            // }

            // let ref query = std::str::from_utf8(resource.data.as_ref())
            //     .unwrap()
            //     .to_string();

            // let mut vars: HashMap<String, _> = HashMap::new();
            // vars.insert(WHERECLAUSE_PLACEHOLDER.to_string(), whereClause);
            // vars.insert(LIMIT_PLACEHOLDER.to_string(), limitation);
            // let queryTemplate = strfmt(sqlQuery, &vars).unwrap();

            let results = sql_query(sqlQuery).load::<T>(connector);
            if let Ok(pizdDta) = results {
                return Ok(pizdDta);
            } else {
                return Err(results.err().unwrap());
            }
        }

        Err(diesel::result::Error::NotFound)
    }
}
