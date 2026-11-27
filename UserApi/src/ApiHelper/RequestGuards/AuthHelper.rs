/// Authentication helper module for OpenID Connect (OIDC) operations.
///
/// This module provides functionality for handling OIDC authentication flows, including:
/// - Token exchange (authorization code grant)
/// - Token refresh (refresh token grant)
/// - URL configuration for various OIDC endpoints (login, logout, auth, token, etc.)
///
/// # Structures
///
/// - `TokenResponse`: Represents the response from a token endpoint containing access tokens,
///   refresh tokens, and related metadata.
/// - `UmaDecisionResponse`: Represents a User-Managed Access (UMA) decision response.
///
/// # Functions
///
/// ## URL Configuration
/// - `loginurl()`: Returns the configured login URL
/// - `logouturl()`: Returns the configured logout URL
/// - `authurl()`: Returns the configured authorization URL
/// - `ldaptokenurl()`: Returns the configured LDAP token endpoint URL
/// - `kctokenurl()`: Returns the configured Keycloak token endpoint URL
///
/// ## Token Operations
/// - `exchange_code_for_tokens()`: Exchanges an authorization code for access and refresh tokens
/// - `refresh_tokens()`: Refreshes expired access tokens using a refresh token
///
/// ## Utility Functions
/// - `build_form_pairs()`: Builds URL-encoded form data from key-value pairs
///
/// # Panics
///
/// Functions will panic if required OIDC URLs are missing from configuration or if URL parsing fails.
pub(crate) mod AuthHelper {
    use crate::ApiHelper::RequestGuards::{
        NetworkResponse::NetworkResponse,
        Urls::OIUrlType,
        post_oi_endpoint,
    };
    use crate::ApiHelper::Http::FORM_HEADER;
    use dyn_fmt::AsStrFormatExt;
    use reqwest::Url;
    use serde::Deserialize;
    use std::{ path::PathBuf, str::FromStr };
    use ApplicationConfig::MainConfig;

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

    pub(crate) fn loginurl(config: &MainConfig) -> Url {
        configured_url(config, OIUrlType::LoginUrl)
    }

    pub(crate) fn logouturl(config: &MainConfig) -> Url {
        configured_url(config, OIUrlType::LogoutUrl)
    }

    #[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
    pub(crate) fn authurl(config: &MainConfig) -> Url {
        configured_url(config, OIUrlType::AuthUrl)
    }

    pub(crate) fn ldaptokenurl(config: &MainConfig) -> Url {
        configured_url(config, OIUrlType::LDAPTokenUrl)
    }

    pub(crate) fn kctokenurl(config: &MainConfig) -> Url {
        configured_url(config, OIUrlType::KCTokenUrl)
    }

    pub(crate) fn userinfourl(config: &MainConfig) -> Url {
        configured_url(config, OIUrlType::UsrInfoUrl)
    }

    pub(crate) fn _configurl(config: &MainConfig) -> Url {
        configured_url(config, OIUrlType::ConfigUrl)
    }

    fn configured_url(config: &MainConfig, url_type: OIUrlType) -> Url {
        let url_type_name = url_type.to_string();
        let url = getUrl(config, &url_type_name).unwrap_or_else(|| {
            panic!("Missing configured OIDC URL for {url_type_name}");
        });

        Url::from_str(&url).unwrap_or_else(|error| {
            panic!("Invalid configured OIDC URL for {url_type_name}: {error}");
        })
    }

    pub(crate) fn build_form_pairs(params: &[(&str, &str)]) -> Vec<String> {
        params
            .iter()
            .map(|(key, value)| { format!("{}={}", *key, *value) })
            .collect::<Vec<String>>()
    }

    pub(crate) async fn exchange_code_for_tokens(
        config: &MainConfig,
        path: &PathBuf,
        code: &str,
        client_id: &str,
        client_secret: &str,
        redirect_endpoint: &str,
        kc_tokenurl_endpoint: &str,
        request_id: uuid::Uuid
    ) -> Result<TokenResponse, NetworkResponse> {
        let params = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_endpoint),
            ("client_id", client_id),
        ];

        let auth = format!("{}:{}", client_id, client_secret);
        let ref url_encoded_data = build_form_pairs(&params);

        let result = (match
            post_oi_endpoint::<TokenResponse>(
                config,
                path,
                url_encoded_data,
                FORM_HEADER,
                "",
                &auth,
                kc_tokenurl_endpoint,
                "TOKEN_EXCHANGE",
                request_id
            ).await
        {
            Ok(tokens) => Ok(tokens),
            Err(error) => Err(NetworkResponse::BadRequest(error)),
        })?;

        Ok(result)
    }

    pub(crate) async fn refresh_tokens(
        config: &MainConfig,
        path: &PathBuf,
        refresh_token: &str,
        endpoint: &str,
        request_id: uuid::Uuid
    ) -> Result<TokenResponse, NetworkResponse> {
        let main_config = config;
        let params = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", main_config.oiclientid.as_str()),
        ];

        let auth = format!("{}:{}", main_config.oiclientid, main_config.oiclientsecret);
        let ref url_encoded_data = build_form_pairs(&params);

        let result = (match
            post_oi_endpoint::<TokenResponse>(
                config,
                path,
                url_encoded_data,
                FORM_HEADER,
                "",
                &auth,
                endpoint,
                "TOKEN_REFRESH",
                request_id
            ).await
        {
            Ok(tokens) => Ok(tokens),
            Err(error) => Err(NetworkResponse::BadRequest(error)),
        })?;

        Ok(result)
    }

    fn getUrl(config: &MainConfig, urlType: &str) -> Option<String> {
        let main_config = config;
        let token_type = urlType.parse::<OIUrlType>();

        if let Ok(query) = token_type {
            match query {
                OIUrlType::LoginUrl => {
                    return Some(main_config.loginurl.clone());
                }
                OIUrlType::LogoutUrl => {
                    let url = main_config.oilogoutendpoint.format(
                        &[
                            main_config.oikeycloakbase.trim_end_matches('/'),
                            &main_config.oirealm,
                            &main_config.oiclientid,
                        ]
                    );

                    return Some(url);
                }
                OIUrlType::AuthUrl => {
                    let url = main_config.oiauthendpoint.format(
                        &[main_config.oikeycloakbase.trim_end_matches('/'), &main_config.oirealm]
                    );

                    return Some(url);
                }
                OIUrlType::LDAPTokenUrl => {
                    let url = main_config.oildaptokenendpoint.format(
                        &[main_config.oikeycloakbase.trim_end_matches('/'), &main_config.oirealm]
                    );

                    return Some(url);
                }
                OIUrlType::KCTokenUrl => {
                    let url = main_config.oikeycloaktokenendpoint.format(
                        &[main_config.oikeycloakbase.trim_end_matches('/'), &main_config.oirealm]
                    );

                    return Some(url);
                }
                OIUrlType::UsrInfoUrl => {
                    let url = main_config.oiuserinfo.format(
                        &[main_config.oikeycloakbase.trim_end_matches('/'), &main_config.oirealm]
                    );

                    return Some(url);
                }
                OIUrlType::ConfigUrl => {
                    return Some(main_config.oildapconfigurationendpoint.clone());
                }
            }
        }

        None
    }
}
