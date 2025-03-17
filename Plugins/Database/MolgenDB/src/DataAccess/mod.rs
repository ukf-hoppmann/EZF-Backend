pub(crate) mod PatientReader;

pub mod SqlScripts {
    use rust_embed::RustEmbed;
    use Infrastructure::Datasource::QueryType;

    #[derive(RustEmbed)]
    #[folder = "sqlscripts/"]
    pub struct Assets;

    //pub(crate) const LIMIT: &'static str = "Limit.sql";
    const QUERY_PATIENTLIST: &'static str = "Patients.sql";
    // pub(crate) const WHERECLAUSE_PATIENT_ID: &'static str = "WhereClausePatientID.sql";
    // pub(crate) const WHERECLAUSE_GE_CHANGED: &'static str = "WhereClauseGEChanged.sql";
    // pub(crate) const WHERECLAUSE_GT_CHANGED: &'static str = "WhereClauseGTChanged.sql";
    // pub(crate) const WHERECLAUSE_GT_CREATED: &'static str = "WhereClauseGTCreated.sql";
    // pub(crate) const WHERECLAUSE_LE_CREATED_OR_CHANGED: &'static str =
    //     "WhereClauseLECreatedORChanged.sql";
    // pub(crate) const WHERECLAUSE_BETWEEN_CREATED_OR_CHANGED: &'static str =
    //     "WhereClauseBetweenCreateORChanged.sql";

    pub(crate) fn GetQueryExpression(queries: &Vec<String>) -> Option<String> {
        for query in queries {
            let test = query.parse::<QueryType>();
            if let Ok(query) = test {
                match query {
                    QueryType::QueryPatientlist => {
                        let ref resourceOption = Assets::get(QUERY_PATIENTLIST);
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
        }

        None
    }
}
