pub(crate) mod ProcessReader;

pub(crate) mod SqlScripts {
    use rust_embed::RustEmbed;
    use Infrastructure::Datasource::{QueryType, WriteToDBType};

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/query/"]
    struct QueryAssets;

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/update_insert/"]
    struct InsertOrUpdateAssets;

    // Select ----------------------------
    const QUERY_USER: &'static str = "user.sql";
    const QUERY_PATIENTRESULTDATA: &'static str = "patientResultData.sql";
    const QUERY_PATIENTLISTRESULTDATA: &'static str = "patientListResultData.sql";
    const QUERY_ENUMVALUERESULTDATA: &'static str = "enumValueResultData.sql";
    const QUERY_ENUMOPTIONSRESULTDATA: &'static str = "enumOptionsResultData.sql";
    const QUERY_FORMVALUERESULTDATA: &'static str = "formValueResultData.sql";
    const QUERY_FORMLISTRESULTDATA: &'static str = "formListResultData.sql";
    const QUERY_FIELDLISTRESULTDATA: &'static str = "fieldListResultData.sql";
    const QUERY_FORMVALUEIDRESULTDATA: &'static str = "formValueIdResultData.sql";

    // Insert or update ------------------
    const INSERT_OR_UPDATE_FORMVALUES: &'static str = "formvalues.sql";

    pub(crate) fn GetQueryExpression(query: &str) -> Option<String> {
        let test = query.parse::<QueryType>();
        if let Ok(query) = test {
            match query {
                QueryType::QueryUser => {
                    let ref resourceOption = QueryAssets::get(QUERY_USER);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PATIENTRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientListResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_PATIENTLISTRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormListResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMLISTRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFieldListResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FIELDLISTRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryEnumOptionsResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_ENUMOPTIONSRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormValueResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMVALUERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryEnumValueResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_ENUMVALUERESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryFormValueIdResultData => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMVALUEIDRESULTDATA);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }

                _ => unreachable!(),
            }
        }

        None
    }

    pub(crate) fn GetWriteExpression(writer: &str) -> Option<String> {
        let test = writer.parse::<WriteToDBType>();
        if let Ok(writeType) = test {
            match writeType {
                WriteToDBType::InsertOrUpdateFormValues => {
                    let ref resourceOption = InsertOrUpdateAssets::get(INSERT_OR_UPDATE_FORMVALUES);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                _ => unimplemented!(),
            }
        }

        None
    }
}
