#[cfg(test)]
mod databasetests {
    use odbc::safe::AutocommitOn;
    use Common::Database::{
        MsSql::ConnectionFactory::establishODBCConnector, Odbc::Engine::OdbcQueryFacotry::LoadData,
    };
    use Infrastructure::Datasource::QueryType;

    use crate::{
        DataAccess::SqlScripts::GetQueryExpression, InternalData::Scheme::PatientResultData,
    };

    #[test]
    fn read_patients_with_odbc() {
        let mut result = false;
        let env = odbc::create_environment_v3().map_err(|e| e.unwrap());
        if let Ok(e) = env {
            let path = UseCases::GetPluginDatabaseConfigPath(
                &Infrastructure::Datasource::KindOfDatabase::MolgenDB.to_string(),
            );
            let absolute_path =
                path.join(Infrastructure::Datasource::PLUGIN_CONFIGFILE.to_string());
            let configfile = absolute_path.to_str().unwrap().to_string();

            let readResult = Common::Helper::Functions::readfiletostring(&configfile);
            if let Ok(json) = readResult.as_ref() {
                let path = std::path::PathBuf::from(&configfile)
                    .parent()
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                let config = Common::Database::MsSql::Config::Config::builder()
                    .read_config(json)
                    .unwrap()
                    .build(Some(&path));

                // Establish a connection to the database using the ODBC configuration.
                let connectionResult = establishODBCConnector(&e, &config);
                result = connectionResult.is_ok();
                if let Ok(connector) = connectionResult {
                    let ref id = 45395227;
                    let expression =
                        GetQueryExpression(&QueryType::QueryPatientResultData.to_string()).unwrap();
                    if let Ok(patients) =
                        LoadData::<PatientResultData, AutocommitOn>(&expression, &[id], &connector)
                    {
                        result = !patients.is_empty();
                    }
                }
            }
        }

        assert!(result);
    }
}
