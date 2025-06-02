//! This module provides user authorization related utilities, including URL generation for login/logout
//! and user persistence logic for the EZF-Backend User API.
//!
//! # Functions
//!
//! - `loginurl() -> Url`  
//!   Returns the login URL as a `reqwest::Url` by resolving the configured login endpoint.
//!
//! - `logouturl() -> Url`  
//!   Returns the logout URL as a `reqwest::Url` by resolving the configured logout endpoint.
//!
//! - `processPersistUser(userAsJson: &str) -> anyhow::Result<Box<dyn IResponse>, String>`  
//!   Persists a user to the database using the provided JSON string. Returns a boxed response on success,
//!   or an error string if the operation fails or the database returns an error.
//!
//! # Internal Functions
//!
//! - `getUrl(urlType: &str) -> Option<String>`  
//!   Resolves a URL string for the given `OIUrlType` (either login or logout), using configuration values.
//!
//! # Dependencies
//!
//! This module depends on configuration factories, protocol creation, and response interfaces from the
//! infrastructure and use case layers, as well as external crates such as `base64`, `rand`, `reqwest`, and `serde_json`.
pub(crate) mod UserAuthorization {
    use crate::ApiHelper::RequestGuards::Urls::OIUrlType;
    use base64::{engine::general_purpose, Engine};
    use dyn_fmt::AsStrFormatExt;
    use rand::Rng;
    use reqwest::Url;
    use std::str::FromStr;
    use Infrastructure::{
        BuildOperationHandler,
        Datasource::{KindOfDatabase, WriteToDBType},
        MainSetup::MainConfigFactory,
    };
    use UseCases::Interfaces::IResponse::IResponse;

    pub(crate) fn loginurl() -> Url {
        let url = getUrl(&OIUrlType::LoginUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn logouturl() -> Url {
        let url = getUrl(&OIUrlType::LogoutUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn processPersistUser(
        username: &str,
        userAsJson: &str,
    ) -> anyhow::Result<Box<dyn IResponse>, String> {
        let protocol = UseCases::GeneralFunctionFactory::CreateProtocol(
            &UseCases::Protocol::GeneralFuncton::SetUserToDatabase.to_string(),
            &format!(
                "{}|{}",
                KindOfDatabase::MolgenDB.to_string(),
                format!(
                    "{};{}:{}:{}",
                    username,
                    general_purpose::STANDARD.encode(userAsJson),
                    WriteToDBType::InsertUser.to_string(),
                    WriteToDBType::UpdateUser.to_string(),
                )
            ),
        );

        let responseResult = UseCases::ApplyPatientManager(None, &protocol, BuildOperationHandler);
        let response = match responseResult {
            Ok(response) => response,
            Err(_) => {
                return Err(format!(
                    "Database -> {}",
                    responseResult.err().unwrap().to_string()
                ));
            }
        };

        if let Ok(json) = response.getRepository().to_json(true) {
            let conversion = serde_json::from_str::<Entities::Data::Result::ResultData>(&json);
            if conversion.is_err() {
                let conversion = serde_json::from_str::<Entities::Data::Error::ErrorData>(&json);
                if conversion.is_ok() {
                    return Err(format!("Database -> {}", conversion.unwrap().error));
                }
            }
        }

        Ok(response)
    }

    fn getUrl(urlType: &str) -> Option<String> {
        let test = urlType.parse::<OIUrlType>();
        if let Ok(query) = test {
            match query {
                OIUrlType::LoginUrl => {
                    let mainConfig = MainConfigFactory::getConfig();

                    let mut rng = rand::rng();
                    let nonce = rng.random_range(10000000..99999999).to_string();

                    let url = mainConfig.oiloginaddr.format(&[
                        mainConfig.oiaudienceid,
                        mainConfig.oiredirectendpoint,
                        nonce,
                    ]);
                    return Some(url);
                }
                OIUrlType::LogoutUrl => {
                    let mainConfig = MainConfigFactory::getConfig();
                    return Some(mainConfig.oilogoutaddr);
                }
            }
        }

        None
    }
}
