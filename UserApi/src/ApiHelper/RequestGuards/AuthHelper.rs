//! Authentication helper utilities for building OpenID Connect (OIDC) URLs
//! and exchanging authorization codes / refresh tokens with Keycloak.
//!
//! This module centralizes:
//! - Resolution of configured OIDC-related endpoints (login, logout, auth, token, config)
//! - Parsing endpoint URLs into `reqwest::Url`
//! - Token exchange via the authorization-code grant flow
//! - Token refresh via the refresh-token grant flow

pub(crate) mod AuthHelper {
    use crate::{
        ApiHelper::RequestGuards::{
            NetworkResponse::NetworkResponse,
            Urls::OIUrlType,
            post_oi_endpoint,
        },
        RestApi::ApiDef::OidcConfig,
    };
    use Common::Net::SecureHttp::FORM_HEADER;
    use dyn_fmt::AsStrFormatExt;
    use reqwest::Url;
    use serde::Deserialize;
    use std::{ path::PathBuf, str::FromStr };
    use Infrastructure::MainSetup::MainConfigFactory;

    /// Token payload returned by the OIDC token endpoint.
    ///
    /// Keycloak returns this shape for both `authorization_code` and
    /// `refresh_token` grant requests. When refresh token rotation is enabled,
    /// a refresh response can contain a new `refresh_token`; callers must store
    /// that new value and discard the previous one.
    #[allow(unused)]
    #[derive(Debug, Clone, Deserialize)]
    pub(crate) struct TokenResponse {
        pub access_token: String,
        pub expires_in: u64,
        pub refresh_token: Option<String>,
        pub refresh_expires_in: Option<u64>,
        pub id_token: Option<String>,
        pub token_type: String,
        pub scope: Option<String>,
    }

    #[derive(Debug, Deserialize)]
    pub(crate) struct UmaDecisionResponse {
        pub result: bool,
    }

    pub(crate) fn loginurl() -> Url {
        let url = getUrl(&OIUrlType::LoginUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn logouturl() -> Url {
        let url = getUrl(&OIUrlType::LogoutUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn authurl() -> Url {
        let url = getUrl(&OIUrlType::AuthUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn ldaptokenurl() -> Url {
        let url = getUrl(&OIUrlType::LDAPTokenUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn kctokenurl() -> Url {
        let url = getUrl(&OIUrlType::KCTokenUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn configurl() -> Url {
        let url = getUrl(&OIUrlType::ConfigUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn build_form_pairs(params: &[(&str, &str)]) -> Vec<String> {
        params
            .iter()
            .map(|(key, value)| { format!("{}={}", *key, *value) })
            .collect::<Vec<String>>()
    }

    pub(crate) async fn exchange_code_for_tokens(
        path: &PathBuf,
        code: &str,
        cfg: &OidcConfig,
        endpoint: &str
    ) -> Result<TokenResponse, NetworkResponse> {
        let params = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", cfg.redirect_uri.as_str()),
            ("client_id", cfg.client_id.as_str()),
        ];

        let auth = format!("{}:{}", cfg.client_id, cfg.client_secret);
        let ref url_encoded_data = build_form_pairs(&params);

        let result = (match
            post_oi_endpoint::<TokenResponse>(
                path,
                url_encoded_data,
                FORM_HEADER,
                "",
                &auth,
                endpoint
            ).await
        {
            Some(tokens) => Ok(tokens),
            None =>
                Err(
                    NetworkResponse::BadRequest(
                        "Token exchange failed for authorization_code grant".to_string()
                    )
                ),
        })?;

        Ok(result)
    }

    /// Refreshes the Keycloak access token by using the backend-held refresh token.
    ///
    /// The frontend is not involved in this flow. The request guard can call this
    /// function when the stored access/id token has expired. If Keycloak returns a
    /// rotated refresh token, the caller must persist the new refresh token and
    /// remove the old one from the session store.
    pub(crate) async fn refresh_tokens(
        path: &PathBuf,
        refresh_token: &str,
        endpoint: &str
    ) -> Result<TokenResponse, NetworkResponse> {
        let main_config = MainConfigFactory::getConfig();
        let params = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", main_config.oiclientid.as_str()),
        ];

        let auth = format!("{}:{}", main_config.oiclientid, main_config.oiclientsecret);
        let ref url_encoded_data = build_form_pairs(&params);

        let result = (match
            post_oi_endpoint::<TokenResponse>(
                path,
                url_encoded_data,
                FORM_HEADER,
                "",
                &auth,
                endpoint
            ).await
        {
            Some(tokens) => Ok(tokens),
            None =>
                Err(
                    NetworkResponse::BadRequest(
                        "Token refresh failed for refresh_token grant".to_string()
                    )
                ),
        })?;

        Ok(result)
    }

    fn getUrl(urlType: &str) -> Option<String> {
        let token_type = urlType.parse::<OIUrlType>();

        if let Ok(query) = token_type {
            match query {
                OIUrlType::LoginUrl => {
                    let mainConfig = MainConfigFactory::getConfig();
                    return Some(mainConfig.loginurl);
                }
                OIUrlType::LogoutUrl => {
                    let mainConfig = MainConfigFactory::getConfig();
                    let url = mainConfig.oilogoutendpoint.format(
                        &[
                            mainConfig.oikeycloakbase.trim_end_matches('/'),
                            &mainConfig.oirealm,
                            &mainConfig.oiclientid,
                        ]
                    );

                    return Some(url);
                }
                OIUrlType::AuthUrl => {
                    let mainConfig = MainConfigFactory::getConfig();
                    let url = mainConfig.oiauthendpoint.format(
                        &[mainConfig.oikeycloakbase.trim_end_matches('/'), &mainConfig.oirealm]
                    );

                    return Some(url);
                }
                OIUrlType::LDAPTokenUrl => {
                    let mainConfig = MainConfigFactory::getConfig();
                    let url = mainConfig.oildaptokenendpoint.format(
                        &[mainConfig.oikeycloakbase.trim_end_matches('/'), &mainConfig.oirealm]
                    );

                    return Some(url);
                }
                OIUrlType::KCTokenUrl => {
                    let mainConfig = MainConfigFactory::getConfig();
                    let url = mainConfig.oikeycloaktokenendpoint.format(
                        &[mainConfig.oikeycloakbase.trim_end_matches('/'), &mainConfig.oirealm]
                    );

                    return Some(url);
                }
                OIUrlType::ConfigUrl => {
                    let mainConfig = MainConfigFactory::getConfig();
                    return Some(mainConfig.oildapconfigurationendpoint);
                }
            }
        }

        None
    }
}
