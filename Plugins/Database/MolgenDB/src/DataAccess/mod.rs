pub(crate) mod ProcessReader;

pub mod SqlScripts {
    use rust_embed::RustEmbed;
    use Infrastructure::Datasource::QueryType;

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/query/"]
    struct QueryAssets;

    const QUERY_PATIENT: &'static str = "patient.sql";
    const QUERY_PATIENTLIST: &'static str = "patients.sql";
    const QUERY_PROCESFORMLIST: &'static str = "processforms.sql";
    const QUERY_FORMFIELDSLIST: &'static str = "formfields.sql";
    const QUERY_ENUMOPTIONSLIST: &'static str = "enumoptions.sql";
    const QUERY_FIELDVALUERESULT: &'static str = "values.sql";

    pub(crate) fn GetQueryExpression(query: &str) -> Option<String> {
        let test = query.parse::<QueryType>();
        if let Ok(query) = test {
            match query {
                QueryType::QuerySinglePatient => {
                    let ref resourceOption = QueryAssets::get(QUERY_PATIENT);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientlist => {
                    let ref resourceOption = QueryAssets::get(QUERY_PATIENTLIST);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientProcessForm => {
                    let ref resourceOption = QueryAssets::get(QUERY_PROCESFORMLIST);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryPatientProcessFormFields => {
                    let ref resourceOption = QueryAssets::get(QUERY_FORMFIELDSLIST);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryEnumOptionsList => {
                    let ref resourceOption = QueryAssets::get(QUERY_ENUMOPTIONSLIST);
                    if let Some(resource) = resourceOption.as_ref() {
                        let expression = std::str::from_utf8(resource.data.as_ref())
                            .unwrap()
                            .to_string();
                        return Some(expression);
                    }
                }
                QueryType::QueryValue => {
                    let ref resourceOption = QueryAssets::get(QUERY_FIELDVALUERESULT);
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
