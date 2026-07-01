//! Authentication helper utilities for building OpenID Connect (OIDC) URLs
//! and exchanging an authorization code for tokens.
//!
//! This module centralizes:
//! - Resolution of configured OIDC-related endpoints (login, logout, auth, token, config)
//! - Parsing endpoint URLs into `reqwest::Url`
//! - Token exchange via the authorization code grant flow

/// Token payload returned by the OIDC token endpoint.
///
/// Contains the access token and optional refresh/id token fields, together
/// with expiration metadata and scope information.
#[doc = " "]
/// # Fields
/// - `access_token`: Bearer token used to access protected resources.
/// - `expires_in`: Lifetime of the access token in seconds.
/// - `refresh_token`: Optional token used to refresh expired access tokens.
/// - `refresh_expires_in`: Optional lifetime of the refresh token in seconds.
/// - `id_token`: Optional ID token (JWT) containing identity claims.
/// - `token_type`: Token type (commonly `Bearer`).
/// - `scope`: Optional granted scope string.

/// Returns the configured login endpoint as a parsed `Url`.
///
/// # Panics
/// Panics if the configured login URL is missing or invalid.

/// Returns the configured logout endpoint as a parsed `Url`.
///
/// # Panics
/// Panics if the configured logout URL is missing or invalid.

/// Returns the configured authorization endpoint as a parsed `Url`.
///
/// # Panics
/// Panics if the configured auth URL is missing or invalid.

/// Returns the configured LDAP token endpoint as a parsed `Url`.
///
/// # Panics
/// Panics if the configured LDAP token URL is missing or invalid.

/// Returns the configured Keycloak token endpoint as a parsed `Url`.
///
/// # Panics
/// Panics if the configured token URL is missing or invalid.

/// Returns the configured OIDC discovery/configuration endpoint as a parsed `Url`.
///
/// # Panics
/// Panics if the configured config URL is missing or invalid.

/// Exchanges an authorization `code` for tokens using the token endpoint.
///
/// Builds a form-encoded authorization-code grant request and submits it
/// through `post_oi_endpoint`.
///
/// # Parameters
/// - `path`: Context path used by the network helper.
/// - `code`: Authorization code received from the authorization server.
/// - `cfg`: OIDC client configuration (`client_id`, `client_secret`, `redirect_uri`).
/// - `endpoint`: Token endpoint URL.
///
/// # Returns
/// - `Ok(TokenResponse)` on successful token exchange.
/// - `Err(NetworkResponse::BadRequest)` if the exchange fails.
///
/// # Notes
/// Uses HTTP Basic-style credential material (`client_id:client_secret`) as
/// expected by the underlying request helper.

/// Resolves a configured URL string for the provided `OIUrlType` identifier.
///
/// Supported values include login, logout, auth, LDAP token, Keycloak token,
/// and configuration endpoints.
///
/// # Returns
/// - `Some(String)` when the URL type is recognized and configuration exists.
/// - `None` when parsing the URL type fails.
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

    #[allow(unused)]
    #[derive(Debug, Deserialize)]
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

    pub(crate) async fn exchange_code_for_tokens(
        path: &PathBuf,
        code: &str,
        cfg: &OidcConfig,
        endpoint: &str
    ) -> Result<TokenResponse, NetworkResponse> {
        let token_url = endpoint;

        let params = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", cfg.redirect_uri.as_str()),
            ("client_id", cfg.client_id.as_str()),
        ];

        let form_body = format!(
            "grant_type={}&code={}&redirect_uri={}&client_id={}",
            params[0].1,
            params[1].1,
            params[2].1,
            params[3].1
        );

        let auth = format!("{}:{}", cfg.client_id, cfg.client_secret);
        let url_encoded_data = form_body
            .split('&')
            .map(|s| s.to_string())
            .collect::<Vec<String>>();

        let result = (match
            post_oi_endpoint::<TokenResponse>(
                path,
                url_encoded_data,
                FORM_HEADER,
                "",
                &auth,
                &token_url
            ).await
        {
            Some(tokens) => Ok(tokens),
            None =>
                Err(
                    NetworkResponse::BadRequest(
                        format!("Token exchange failed: body={}", form_body)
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
