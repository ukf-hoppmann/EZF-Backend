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
    use dyn_fmt::AsStrFormatExt;
    use rand::Rng;
    use reqwest::Url;
    use std::str::FromStr;
    use Infrastructure::MainSetup::MainConfigFactory;

    pub(crate) fn loginurl() -> Url {
        let url = getUrl(&OIUrlType::LoginUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn logouturl() -> Url {
        let url = getUrl(&OIUrlType::LogoutUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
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
