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
    const QUERY_PATIENT: &'static str = "patient.sql";
    const QUERY_PATIENTLIST: &'static str = "patients.sql";
    const QUERY_PROCESFORMLIST: &'static str = "processforms.sql";
    const QUERY_FORMFIELDSLIST: &'static str = "formfields.sql";
    const QUERY_ENUMOPTIONSLIST: &'static str = "enumoptions.sql";
    const QUERY_FIELDVALUERESULT: &'static str = "values.sql";

    // Insert or update ------------------
    const INSERT_OR_UPDATE_FORMVALUES: &'static str = "formvalues.sql";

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
                QueryType::QueryUser => {
                    let ref resourceOption = QueryAssets::get(QUERY_USER);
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
