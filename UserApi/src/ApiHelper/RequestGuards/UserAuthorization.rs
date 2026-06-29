/// Module for handling user authorization and OIDC (OpenID Connect) token management.
///
/// This module provides functionality for:
/// - Retrieving OIDC configuration URLs (login, logout, auth, token endpoints)
/// - Exchanging authorization codes for access tokens
/// - Managing token responses and authentication flows
///
/// # Structures
/// - [`TokenResponse`]: Represents the response from a token exchange containing access tokens and metadata
///
/// # Public Functions
/// - [`loginurl()`]: Returns the login URL for user authentication
/// - [`logouturl()`]: Returns the logout URL for session termination
/// - [`authurl()`]: Returns the authorization endpoint URL
/// - [`ldaptokenurl()`]: Returns the LDAP token endpoint URL
/// - [`kctokenurl()`]: Returns the Keycloak token endpoint URL
/// - [`configurl()`]: Returns the LDAP configuration endpoint URL
/// - [`exchange_code_for_tokens()`]: Exchanges an authorization code for tokens using OAuth2 flow
///
/// # Example
/// ```ignore
/// let token_response = exchange_code_for_tokens(
///     "auth_code",
///     &oidc_config,
///     "https://token.endpoint"
/// ).await?;
/// ```
pub(crate) mod UserAuthorization {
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
