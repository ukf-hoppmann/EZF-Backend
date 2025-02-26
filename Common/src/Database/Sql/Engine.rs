pub mod QueryFactory {
    use std::collections::HashMap;
    use strfmt::strfmt;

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
}
