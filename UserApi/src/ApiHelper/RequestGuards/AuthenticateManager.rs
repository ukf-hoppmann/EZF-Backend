//! # AuthenticateManager
//!
//! This module provides authentication and session management functionality for
//! OpenID Connect (OIDC) / Keycloak-based authentication flows.
//!
//! ## Overview
//!
//! The module supports two identity source modes:
//! - **LdapBoundary**: Authenticates via an LDAP boundary service that exchanges a Keycloak token for an LDAP token.
//! - **Keycloak**: Authenticates directly using the Keycloak identity token.
//! - **Auto**: Tries LdapBoundary first, falls back to Keycloak on failure.
//!
//! ## Main Components
//!
//! ### [`LdapToken`]
//! Represents the token response returned by the LDAP boundary service.
//! Contains access token, refresh token, identity token, and expiration metadata.
//!
//! ### [`AuthenticateManager`]
//! Core struct managing authentication state, including:
//! - OpenID Connect configuration and public key caching
//! - Active session token storage ([`StoredToken`])
//! - Authentication, refresh, and logout operations
//!
//! ### `AuthenticateTokenFactory` (module)
//! A singleton-based factory module providing thread-safe, public-facing access
//! to `AuthenticateManager` functionality. Uses a `Mutex<AuthenticateManager>`
//! wrapped in a `OnceLock` for lazy initialization.
//!
//! #### Public Functions
//! - [`AuthenticateTokenFactory::Authenticate`] — Initiates authentication and returns a session cookie.
//! - [`AuthenticateTokenFactory::Refresh`] — Refreshes an existing session using the stored refresh token.
//! - [`AuthenticateTokenFactory::Logout`] — Removes the session cookie and invalidates the session token.
//! - [`AuthenticateTokenFactory::RemoveToken`] — Removes a session token directly.
//! - [`AuthenticateTokenFactory::GetLdapToken`] — Retrieves the stored LDAP resource and identity token for a session.
//! - [`AuthenticateTokenFactory::GetKeycloakAccessToken`] — Retrieves the stored Keycloak access token for a session.
//! - [`AuthenticateTokenFactory::HasValidUserGroup`] — Checks whether a JWT contains a valid/allowed user group.
//! - [`AuthenticateTokenFactory::ExtractUserGroups`] — Extracts user group memberships from a JWT claim.
//! - [`AuthenticateTokenFactory::GetUserIdentifier`] — Constructs a user identifier string from JWT claims.
//! - [`AuthenticateTokenFactory::CreateUserFirstLastName`] — Extracts first and last name from JWT claims.
//!
//! ## Session Tokens
//!
//! Session tokens are cryptographically random 32-byte values encoded as URL-safe base64.
//! They are stored server-side and delivered to the client via a `SID_TOKEN` cookie.
//! Cookie attributes (domain, secure, http-only, same-site, expiry) are configured
//! via [`MainConfigFactory`].
//!
//! ## User Group Authorization
//!
//! Group membership is validated against an allowlist derived from the `oiusergroupkeys`
//! configuration value. Groups are normalized (trimmed, lowercased, leading `/` removed)
//! before comparison. Group claims may be provided as JSON arrays or semicolon/comma-separated strings.
//!
//! ## Token Refresh
//!
//! The [`AuthenticateTokenFactory::Refresh`] function:
//! 1. Retrieves the stored refresh token context for the session.
//! 2. Validates the refresh token has not expired.
//! 3. Exchanges the refresh token with Keycloak for new tokens.
//! 4. Re-validates group membership.
//! 5. Replaces the stored session token with updated token data.
//!
//! ## Helper Functions
//!
//! - [`normalize_group_name`] — Normalizes a group name for case-insensitive, path-insensitive comparison.
use base64::Engine;
use chrono::{ Duration, Utc };
use dyn_fmt::AsStrFormatExt;
use jsonwebtoken::{ errors::ErrorKind, TokenData };
use rocket::{ http::{ Cookie, CookieJar, SameSite }, time::OffsetDateTime };
use serde::Deserialize;
use serde_json::Value;
use std::{ collections::HashMap, env, path::PathBuf };
use uuid::Uuid;
use Common::{
    Interfaces::IAuthorize::IAuthorize,
    Net::AUTHORIZATION_BEARER_HEADER,
    User::SID_TOKEN,
};
use Entities::Data::UserCore::UserCore;
use Infrastructure::MainSetup::MainConfigFactory;
use rand::TryRngCore;
use crate::ApiHelper::RequestGuards::{
    IdentitySource,
    NetworkResponse::NetworkResponse,
    OidcVerifier::OidcVerifier,
};

#[derive(Default, Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LdapToken {
    #[serde(rename = "access_token")]
    pub access_token: String,
    #[serde(rename = "expires_in")]
    pub expires_in: i64,
    #[serde(rename = "refresh_expires_in")]
    pub refresh_expires_in: i64,
    #[serde(rename = "refresh_token")]
    pub refresh_token: String,
    #[serde(rename = "token_type")]
    pub token_type: String,
    #[serde(rename = "id_token")]
    pub id_token: String,
    #[serde(rename = "not-before-policy")]
    pub not_before_policy: i64,
    pub scope: String,
    #[serde(rename = "refresh_token_expires_in")]
    pub refresh_token_expires_in: i64,
    pub resource: String,
    pub access_token_expiration: i64,
}

#[derive(Debug, Default, Clone)]
pub struct AuthenticateManager {
    ldap_verifier: OidcVerifier,
    keycloak_verifier: OidcVerifier,
    tokens: HashMap<String, StoredToken>,
}

#[allow(unused)]
#[derive(Debug, Clone)]
struct StoredToken {
    resource: String,
    id_token: String,
    identity_source: IdentitySource,
    keycloak_access_token: String,
    refresh_token: Option<String>,
    access_token_expires_at: Option<i64>,
    refresh_token_expires_at: Option<i64>,
    session_expires_at: i64,
}

#[derive(Debug, Clone)]
struct RefreshTokenContext {
    refresh_token: String,
    refresh_token_expires_at: Option<i64>,
    identity_source: IdentitySource,
}

fn env_value_or_default(names: &[&str], default_value: &str) -> String {
    names
        .iter()
        .find_map(|name| env::var(name).ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default_value.to_string())
}

fn keycloak_identity_token_audience(default_audience: &str) -> String {
    env_value_or_default(
        &["OIDC_ID_TOKEN_AUDIENCE", "KEYCLOAK_ID_TOKEN_AUDIENCE", "AUTH_ID_TOKEN_AUDIENCE"],
        default_audience
    )
}

fn keycloak_access_token_audience(default_audience: &str) -> String {
    env_value_or_default(
        &[
            "OIDC_ACCESS_TOKEN_AUDIENCE",
            "KEYCLOAK_ACCESS_TOKEN_AUDIENCE",
            "AUTH_ACCESS_TOKEN_AUDIENCE",
        ],
        default_audience
    )
}

fn claim_as_string(jwt: &TokenData<HashMap<String, Value>>, key: &str) -> String {
    jwt.claims
        .get(key)
        .and_then(|value| value.as_str().map(|value| value.to_string()))
        .unwrap_or_default()
}

fn claim_as_string_with_default(
    jwt: &TokenData<HashMap<String, Value>>,
    keys: &[&str],
    index: usize,
    default_key: &str
) -> String {
    let key = keys.get(index).copied().unwrap_or(default_key).trim();
    let key = if key.is_empty() { default_key } else { key };
    claim_as_string(jwt, key)
}

fn sid_from_claim(jwt: &TokenData<HashMap<String, Value>>, sidkey: &str) -> Option<String> {
    let sid = claim_as_string(jwt, sidkey);
    if sid.is_empty() {
        None
    } else {
        Some(sid)
    }
}

fn create_session_id() -> Result<String, rand::rand_core::OsError> {
    let mut bytes = [0u8; 32];
    let mut rnd = rand::rngs::OsRng;
    rnd.try_fill_bytes(&mut bytes)?;

    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

fn expires_at_from_now(expires_in_seconds: Option<u64>) -> Option<i64> {
    expires_in_seconds.map(|seconds| Utc::now().timestamp() + (seconds as i64))
}

fn configured_group_claim(usergroupkeys: &str) -> &str {
    let claim = usergroupkeys.split(';').next().unwrap_or("groups").trim();
    if claim.is_empty() {
        "groups"
    } else {
        claim
    }
}

fn string_values_from_claim(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) =>
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect(),
        Value::String(item) =>
            item
                .split(&[',', ';'][..])
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn normalize_group_name(group: &str) -> String {
    group.trim().trim_start_matches('/').to_lowercase()
}

impl AuthenticateManager {
    fn ExtractUserGroups(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str
    ) -> Vec<String> {
        let claim = configured_group_claim(usergroupkeys);
        jwt.claims.get(claim).map(string_values_from_claim).unwrap_or_default()
    }
}

impl IAuthorize for AuthenticateManager {
    fn GetSid(&self, jwt: &TokenData<HashMap<String, serde_json::Value>>, sidkey: &str) -> String {
        sid_from_claim(jwt, sidkey).unwrap_or_default()
    }

    fn CreateUserObject(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> String {
        let params: Vec<&str> = userkeys.split(';').collect();
        let user_id = claim_as_string_with_default(jwt, &params, 0, "sub");
        let user_name = if claim_as_string_with_default(jwt, &params, 1, "unique_name").is_empty() {
            claim_as_string_with_default(jwt, &params, 2, "preferred_username")
        } else {
            claim_as_string_with_default(jwt, &params, 1, "unique_name")
        };
        let first_name = claim_as_string_with_default(jwt, &params, 3, "given_name");
        let last_name = claim_as_string_with_default(jwt, &params, 4, "family_name");

        let user = UserCore {
            id: Uuid::new_v4().to_string(),
            user_id,
            user_name,
            first_name,
            last_name,
            api_key: None,
        };

        match serde_json::to_string(&user) {
            Ok(serialized) => serialized,
            Err(error) => {
                Common::Logging::Logger::Log::Dump(
                    "Unable to serialize authenticated user: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&error.to_string()]
                );
                String::new()
            }
        }
    }

    fn CreateIdentifier(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> String {
        let params: Vec<&str> = userkeys.split(';').collect();
        let user_id = claim_as_string_with_default(jwt, &params, 0, "sub");
        let user_name = if claim_as_string_with_default(jwt, &params, 1, "unique_name").is_empty() {
            claim_as_string_with_default(jwt, &params, 2, "preferred_username")
        } else {
            claim_as_string_with_default(jwt, &params, 1, "unique_name")
        };

        format!("{},{}", user_name, user_id)
    }

    fn HasValidUserGroup(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str
    ) -> bool {
        let allowed_groups = usergroupkeys
            .split(';')
            .skip(1)
            .map(normalize_group_name)
            .filter(|group| !group.is_empty())
            .collect::<Vec<String>>();

        if allowed_groups.is_empty() {
            return false;
        }

        self.ExtractUserGroups(jwt, usergroupkeys)
            .iter()
            .map(|group| normalize_group_name(group))
            .any(|group| allowed_groups.iter().any(|allowed| allowed == &group))
    }
}

impl AuthenticateManager {
    fn CreateUserFirstLastName(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> (String, String) {
        let params: Vec<&str> = userkeys.split(';').collect();
        (
            claim_as_string_with_default(jwt, &params, 3, "given_name"),
            claim_as_string_with_default(jwt, &params, 4, "family_name"),
        )
    }

    fn keycloak_access_token_data(
        &self,
        kc_token: &str,
        default_audience: &str
    ) -> Option<TokenData<HashMap<String, Value>>> {
        let audience = keycloak_access_token_audience(default_audience);
        match self.keycloak_verifier.verify(kc_token, &audience) {
            Ok(token_data) => Some(token_data),
            Err(error) => {
                Common::Logging::Logger::Log::Dump(
                    "Keycloak access token validation failed: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&format!("{:?}", error)]
                );
                None
            }
        }
    }

    fn keycloak_identity_token_data(
        &self,
        token: &str,
        default_audience: &str
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        let audience = keycloak_identity_token_audience(default_audience);
        self.keycloak_verifier.verify(token, &audience)
    }

    fn ldap_token_data(
        &self,
        token: &str,
        audience: &str
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        self.ldap_verifier.verify(token, audience)
    }

    async fn load_keycloak_verifier(&mut self, path: &PathBuf) -> bool {
        let main_config = MainConfigFactory::get_config();
        let discovery_url = format!(
            "{}/realms/{}/.well-known/openid-configuration",
            main_config.oikeycloakbase.trim_end_matches('/'),
            main_config.oirealm
        );

        match OidcVerifier::from_discovery(path, &discovery_url).await {
            Ok(verifier) => {
                self.keycloak_verifier = verifier;
                true
            }
            Err(error) => {
                Common::Logging::Logger::Log::Dump(
                    "Unable to initialize Keycloak token verification: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&error]
                );
                false
            }
        }
    }

    async fn load_ldap_verifier(&mut self, path: &PathBuf) -> bool {
        let main_config = MainConfigFactory::get_config();
        match OidcVerifier::from_discovery(path, &main_config.oildapconfigurationendpoint).await {
            Ok(verifier) => {
                self.ldap_verifier = verifier;
                true
            }
            Err(error) => {
                Common::Logging::Logger::Log::Dump(
                    "Unable to initialize LDAP-boundary token verification: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&error]
                );
                false
            }
        }
    }

    async fn load_required_verifiers(
        &mut self,
        path: &PathBuf,
        identity_source: IdentitySource
    ) -> bool {
        if !self.load_keycloak_verifier(path).await {
            return false;
        }

        match identity_source {
            IdentitySource::Keycloak => true,
            IdentitySource::LdapBoundary => self.load_ldap_verifier(path).await,
            IdentitySource::Auto => {
                if !self.load_ldap_verifier(path).await {
                    Common::Logging::Logger::Log::Dump(
                        "LDAP verifier unavailable; auto mode will use direct Keycloak identity.",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Warn,
                        &[]
                    );
                }
                true
            }
        }
    }

    fn create_authenticated_session(
        &mut self,
        user_token_data: &TokenData<HashMap<String, Value>>,
        resource: &str,
        identity_token: &str,
        identity_source: IdentitySource,
        kc_token: &str,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let mainConfig = MainConfigFactory::get_config();

        let keycloak_token_data = self
            .keycloak_access_token_data(kc_token, &mainConfig.oiclientid)
            .ok_or_else(|| {
                NetworkResponse::Unauthorized(
                    "Keycloak access token validation has failed".to_string()
                )
            })?;

        if !self.HasValidUserGroup(&keycloak_token_data, &mainConfig.oiusergroupkeys) {
            let err_msg = "No valid user group found".to_string();
            Common::Logging::Logger::Log::Dump(
                "Authentication error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&err_msg]
            );
            return Err(NetworkResponse::Unauthorized(err_msg));
        }

        let session_token = match create_session_id() {
            Ok(session_token) => session_token,
            Err(error) => {
                let err_msg = error.to_string();
                Common::Logging::Logger::Log::Dump(
                    "Unable to create a random session id: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&err_msg]
                );
                return Err(NetworkResponse::Unauthorized(err_msg));
            }
        };

        let userAsJson = self.CreateUserObject(user_token_data, &mainConfig.oiuserkeys);
        if userAsJson.is_empty() {
            return Err(
                NetworkResponse::Unauthorized(
                    "Creation of user info from token has failed".to_string()
                )
            );
        }
        let userident = self.CreateIdentifier(user_token_data, &mainConfig.oiuserkeys);

        let (given_name, family_name) = self.CreateUserFirstLastName(
            user_token_data,
            &mainConfig.oiuserkeys
        );
        *firstname = given_name;
        *lastname = family_name;

        let persistingResult = crate::ApiHelper::ApiCalls::processPersistUser(
            &userident,
            &userAsJson,
            false
        );

        if let Err(err) = persistingResult {
            let err_msg = err.userMessage;
            Common::Logging::Logger::Log::Dump(
                "Authentication error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&err_msg]
            );
            return Err(NetworkResponse::Unauthorized(err_msg));
        }

        let stored_token = StoredToken {
            resource: resource.to_string(),
            id_token: identity_token.to_string(),
            identity_source,
            keycloak_access_token: kc_token.to_string(),
            refresh_token: kc_refresh_token.map(|token| token.to_string()),
            access_token_expires_at: expires_at_from_now(kc_access_token_expires_in),
            refresh_token_expires_at: expires_at_from_now(kc_refresh_token_expires_in),
            session_expires_at: Utc::now().timestamp() + mainConfig.cookieExpireSeconds,
        };

        if !self.addToken(&session_token, stored_token) {
            return Err(
                NetworkResponse::Unauthorized("Persisting of session token has failed".to_string())
            );
        }

        Common::Logging::Logger::Log::Dump(
            "Logged-in user: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[&format!("\x1b[31m{}\x1b[0m", userident)]
        );

        let expire = Utc::now() + Duration::seconds(mainConfig.cookieExpireSeconds);
        let d_offset = OffsetDateTime::from_unix_timestamp(expire.timestamp()).ok();
        let mut cookie = rocket::http::Cookie
            ::build(rocket::http::Cookie::new(SID_TOKEN, session_token))
            .path("/")
            .same_site(SameSite::Lax)
            .secure(mainConfig.secureCookie)
            .http_only(mainConfig.httpOnlyCookie)
            .expires(d_offset);

        if
            let Some(domain) = mainConfig.domain
                .as_deref()
                .map(str::trim)
                .filter(|domain| !domain.is_empty() && !domain.eq_ignore_ascii_case("localhost"))
        {
            cookie = cookie.domain(domain.to_string());
        }

        Ok(cookie.build())
    }

    async fn authenticate_with_ldap_boundary(
        &mut self,
        path: &PathBuf,
        kc_token: &str,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let result = super::get_oi_endpoint::<LdapToken>(
            path,
            "",
            &AUTHORIZATION_BEARER_HEADER.format(&[kc_token]),
            super::AuthHelper::AuthHelper::ldaptokenurl().as_str()
        ).await;

        let ldap_token = result.ok_or_else(|| {
            NetworkResponse::Unauthorized("Retrieving of LDAP token has failed".to_string())
        })?;

        let ld_token = ldap_token.id_token.as_str();

        let jwtResult = self.ldap_token_data(ld_token, &ldap_token.resource);
        match jwtResult.as_ref() {
            Ok(token_data) =>
                self.create_authenticated_session(
                    token_data,
                    &ldap_token.resource,
                    ld_token,
                    IdentitySource::LdapBoundary,
                    kc_token,
                    kc_refresh_token,
                    kc_access_token_expires_in,
                    kc_refresh_token_expires_in,
                    firstname,
                    lastname
                ),
            Err(err) => {
                let err_msg = format!("JWT decode error from LDAP boundary token: {:?}", err);
                Common::Logging::Logger::Log::Dump(
                    &err_msg,
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[]
                );
                Err(NetworkResponse::Unauthorized(err_msg))
            }
        }
    }

    fn authenticate_with_keycloak_identity(
        &mut self,
        kc_token: &str,
        kc_id_token: Option<&String>,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let mainConfig = MainConfigFactory::get_config();
        let identity_token = kc_id_token
            .map(|token| token.as_str())
            .filter(|token| !token.trim().is_empty())
            .unwrap_or(kc_token);
        let has_id_token = kc_id_token.map(|token| !token.trim().is_empty()).unwrap_or(false);
        let identity_audience = if has_id_token {
            keycloak_identity_token_audience(&mainConfig.oiclientid)
        } else {
            keycloak_access_token_audience(&mainConfig.oiclientid)
        };
        let jwt_result = if has_id_token {
            self.keycloak_identity_token_data(identity_token, &mainConfig.oiclientid)
        } else {
            self.keycloak_verifier.verify(identity_token, &identity_audience)
        };

        match jwt_result.as_ref() {
            Ok(token_data) =>
                self.create_authenticated_session(
                    token_data,
                    &identity_audience,
                    identity_token,
                    IdentitySource::Keycloak,
                    kc_token,
                    kc_refresh_token,
                    kc_access_token_expires_in,
                    kc_refresh_token_expires_in,
                    firstname,
                    lastname
                ),
            Err(error) => {
                let err_msg = format!("Keycloak identity token validation has failed: {:?}", error);

                Common::Logging::Logger::Log::Dump(
                    &err_msg,
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[]
                );
                Err(NetworkResponse::Unauthorized(err_msg))
            }
        }
    }

    async fn authenticate(
        &mut self,
        path: &PathBuf,
        kc_token: &str,
        kc_id_token: Option<&String>,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let mainConfig = MainConfigFactory::get_config();
        let identity_source = IdentitySource::from_configuration(&mainConfig);

        if !self.load_required_verifiers(path, identity_source).await {
            return Err(NetworkResponse::Unauthorized("Verifier could not loaded".to_string()));
        }

        match identity_source {
            IdentitySource::LdapBoundary =>
                self.authenticate_with_ldap_boundary(
                    path,
                    kc_token,
                    kc_refresh_token,
                    kc_access_token_expires_in,
                    kc_refresh_token_expires_in,
                    firstname,
                    lastname
                ).await,
            IdentitySource::Keycloak =>
                self.authenticate_with_keycloak_identity(
                    kc_token,
                    kc_id_token,
                    kc_refresh_token,
                    kc_access_token_expires_in,
                    kc_refresh_token_expires_in,
                    firstname,
                    lastname
                ),
            IdentitySource::Auto =>
                self
                    .authenticate_with_ldap_boundary(
                        path,
                        kc_token,
                        kc_refresh_token,
                        kc_access_token_expires_in,
                        kc_refresh_token_expires_in,
                        firstname,
                        lastname
                    ).await
                    .or_else(|e| {
                        let err_msg = format!(
                            "LDAP boundary authentication has failed: {:?}. Falling back to direct Keycloak identity mode.",
                            e
                        );
                        Common::Logging::Logger::Log::Dump(
                            &err_msg,
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Warn,
                            &[]
                        );
                        self.authenticate_with_keycloak_identity(
                            kc_token,
                            kc_id_token,
                            kc_refresh_token,
                            kc_access_token_expires_in,
                            kc_refresh_token_expires_in,
                            firstname,
                            lastname
                        )
                    }),
        }
    }

    fn logout(&mut self, cookies: &CookieJar<'_>) -> bool {
        let Some(cookie) = cookies.get(SID_TOKEN) else {
            return false;
        };

        let session_token = cookie.value().to_string();
        let removed = self.removeToken(&session_token);
        let main_config = MainConfigFactory::get_config();
        let mut removal = Cookie::build(Cookie::new(SID_TOKEN, "")).path("/");
        if
            let Some(domain) = main_config.domain
                .as_deref()
                .map(str::trim)
                .filter(|domain| !domain.is_empty() && !domain.eq_ignore_ascii_case("localhost"))
        {
            removal = removal.domain(domain.to_string());
        }
        cookies.remove(removal.build());

        removed
    }

    fn purge_expired_sessions(&mut self) {
        let now = Utc::now().timestamp();
        let expired: Vec<String> = self
            .tokens
            .iter()
            .filter(|(_, token)| token.session_expires_at <= now)
            .map(|(session_token, _)| session_token.clone())
            .collect();
        for session_token in expired {
            let _ = crate::ApiHelper::SnvLoad::clear_session_cache_for_token(&session_token);
            self.tokens.remove(&session_token);
        }
    }

    fn addToken(&mut self, session_token: &str, token: StoredToken) -> bool {
        self.purge_expired_sessions();
        if !self.tokens.contains_key(session_token) {
            self.tokens.insert(session_token.to_string(), token);
        }

        let result = self.tokens.contains_key(session_token);
        result
    }

    fn replaceToken(&mut self, session_token: &str, token: StoredToken) -> bool {
        self.purge_expired_sessions();
        self.tokens.insert(session_token.to_string(), token);
        self.tokens.contains_key(session_token)
    }

    fn removeToken(&mut self, session_token: &str) -> bool {
        if self.tokens.remove(session_token).is_some() {
            let _ = crate::ApiHelper::SnvLoad::clear_session_cache_for_token(session_token);
        }

        let result = !self.tokens.contains_key(session_token);
        result
    }

    fn getIdentityToken(
        &mut self,
        session_token: &str
    ) -> Option<(String, String, IdentitySource)> {
        self.purge_expired_sessions();
        self.tokens
            .get(session_token)
            .map(|token| {
                (token.resource.clone(), token.id_token.clone(), token.identity_source)
            })
    }

    fn getKeycloakAccessToken(&mut self, session_token: &str) -> Option<String> {
        self.purge_expired_sessions();
        self.tokens.get(session_token).map(|token| token.keycloak_access_token.clone())
    }

    fn getRefreshContext(&mut self, session_token: &str) -> Option<RefreshTokenContext> {
        self.purge_expired_sessions();
        self.tokens.get(session_token).and_then(|token| {
            token.refresh_token.as_ref().map(|refresh_token| RefreshTokenContext {
                refresh_token: refresh_token.clone(),
                refresh_token_expires_at: token.refresh_token_expires_at,
                identity_source: token.identity_source,
            })
        })
    }
}

pub(crate) mod AuthenticateTokenFactory {
    use crate::ApiHelper::RequestGuards::{
        AuthError,
        AuthHelper::AuthHelper::TokenResponse,
        IdentitySource,
        NetworkResponse::NetworkResponse,
        get_oi_endpoint,
    };
    use chrono::Utc;
    use dyn_fmt::AsStrFormatExt;
    use jsonwebtoken::{ errors::ErrorKind, TokenData };
    use rocket::http::{ Cookie, CookieJar };
    use std::{ collections::HashMap, path::PathBuf, sync::{ Mutex, MutexGuard, OnceLock } };
    use Common::{ Interfaces::IAuthorize::IAuthorize, Net::AUTHORIZATION_BEARER_HEADER };
    use Infrastructure::MainSetup::MainConfigFactory;

    pub(crate) struct SingletonReader {
        pub inner: Mutex<super::AuthenticateManager>,
    }

    fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(super::AuthenticateManager::default()),
        })
    }

    fn lock_manager() -> MutexGuard<'static, super::AuthenticateManager> {
        getInstance()
            .inner.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) async fn Authenticate(
        path: &PathBuf,
        token: &str,
        id_token: Option<&String>,
        refresh_token: Option<&String>,
        access_token_expires_in: Option<u64>,
        refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let path = path.clone();
        let token = token.to_string();
        let id_token = id_token.cloned();
        let refresh_token = refresh_token.cloned();
        let handle = rocket::tokio::runtime::Handle::current();

        let result = rocket::tokio::task
            ::spawn_blocking(move || {
                let result = handle.block_on(async move {
                    let mut manager = super::AuthenticateManager::default();
                    let mut local_firstname = String::default();
                    let mut local_lastname = String::default();

                    let cookie_result = manager.authenticate(
                        &path,
                        &token,
                        id_token.as_ref(),
                        refresh_token.as_ref(),
                        access_token_expires_in,
                        refresh_token_expires_in,
                        &mut local_firstname,
                        &mut local_lastname
                    ).await;

                    let result = match cookie_result {
                        Ok(cookie) => {
                            let super::AuthenticateManager {
                                ldap_verifier,
                                keycloak_verifier,
                                tokens,
                            } = manager;
                            {
                                let mut global_manager = lock_manager();
                                global_manager.ldap_verifier = ldap_verifier;
                                global_manager.keycloak_verifier = keycloak_verifier;
                                global_manager.purge_expired_sessions();
                                global_manager.tokens.extend(tokens);
                            }
                            Ok((cookie, local_firstname, local_lastname))
                        }
                        Err(e) => Err(e),
                    };
                    match result {
                        Ok(r) => Ok(r),
                        Err(e) => Err(e),
                    }
                });
                result
            }).await
            .map_err(|e|
                NetworkResponse::Unauthorized(format!("Authentication task failed: {:?}", e))
            )?;

        match result {
            Ok((cookie, given_name, family_name)) => {
                *firstname = given_name;
                *lastname = family_name;
                Ok(cookie)
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) async fn Refresh(
        path: &PathBuf,
        session_token: &str
    ) -> Result<(String, String), AuthError> {
        let refresh_context = (
            {
                let mut jwt_manager = lock_manager();
                jwt_manager.getRefreshContext(session_token)
            }
        ).ok_or(AuthError::TokenExpired)?;

        if let Some(refresh_expires_at) = refresh_context.refresh_token_expires_at {
            if Utc::now().timestamp() >= refresh_expires_at {
                RemoveToken(session_token);
                return Err(AuthError::TokenExpired);
            }
        }

        let main_config = MainConfigFactory::get_config();
        let keycloak_discovery_url = format!(
            "{}/realms/{}/.well-known/openid-configuration",
            main_config.oikeycloakbase.trim_end_matches('/'),
            main_config.oirealm
        );
        let keycloak_verifier = super::OidcVerifier
            ::from_discovery(path, &keycloak_discovery_url).await
            .map_err(AuthError::OtherError)?;
        let ldap_verifier = match refresh_context.identity_source {
            super::IdentitySource::LdapBoundary =>
                Some(
                    super::OidcVerifier
                        ::from_discovery(path, &main_config.oildapconfigurationendpoint).await
                        .map_err(AuthError::OtherError)?
                ),
            _ => None,
        };

        {
            let mut manager = lock_manager();
            manager.keycloak_verifier = keycloak_verifier;
            if let Some(verifier) = ldap_verifier {
                manager.ldap_verifier = verifier;
            }
        }

        let token_response = crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper
            ::refresh_tokens(
                path,
                &refresh_context.refresh_token,
                crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::kctokenurl().as_str()
            ).await
            .map_err(|err| AuthError::OtherError(format!("{:?}", err)))?;

        if token_response.access_token.is_empty() {
            RemoveToken(session_token);
            return Err(AuthError::TokenExpired);
        }

        match refresh_context.identity_source {
            super::IdentitySource::LdapBoundary =>
                refresh_with_ldap_boundary(
                    path,
                    session_token,
                    &token_response,
                    &refresh_context
                ).await,
            super::IdentitySource::Keycloak =>
                refresh_with_keycloak_identity(
                    session_token,
                    &token_response,
                    &refresh_context
                ).await,
            super::IdentitySource::Auto => {
                RemoveToken(session_token);
                Err(AuthError::InvalidToken)
            }
        }
    }

    async fn refresh_with_ldap_boundary(
        path: &PathBuf,
        session_token: &str,
        token_response: &TokenResponse,
        refresh_context: &super::RefreshTokenContext
    ) -> Result<(String, String), AuthError> {
        let ldap_token = get_oi_endpoint::<super::LdapToken>(
            path,
            "",
            &AUTHORIZATION_BEARER_HEADER.format(&[&token_response.access_token]),
            crate::ApiHelper::RequestGuards::AuthHelper::AuthHelper::ldaptokenurl().as_str()
        ).await.ok_or(AuthError::KeycloakError)?;

        let main_config = MainConfigFactory::get_config();
        let jwt_result = {
            let jwt_manager = lock_manager();
            jwt_manager.ldap_token_data(&ldap_token.id_token, &ldap_token.resource)
        };

        let _token_data = match jwt_result {
            Ok(token_data) => token_data,
            Err(err) => {
                RemoveToken(session_token);
                return Err(
                    AuthError::OtherError(format!("JWT decode error after refresh: {:?}", err))
                );
            }
        };

        let keycloak_token_data = (
            {
                let jwtManager = lock_manager();
                jwtManager.keycloak_access_token_data(
                    &token_response.access_token,
                    &main_config.oiclientid
                )
            }
        ).ok_or(AuthError::InvalidToken)?;

        let has_valid_user_group = {
            let jwtManager = lock_manager();
            jwtManager.HasValidUserGroup(&keycloak_token_data, &main_config.oiusergroupkeys)
        };

        if !has_valid_user_group {
            RemoveToken(session_token);
            return Err(AuthError::Forbidden);
        }

        persist_refreshed_token(
            session_token,
            ldap_token.resource.clone(),
            ldap_token.id_token.clone(),
            IdentitySource::LdapBoundary,
            token_response,
            refresh_context
        )
    }

    async fn refresh_with_keycloak_identity(
        session_token: &str,
        token_response: &TokenResponse,
        refresh_context: &super::RefreshTokenContext
    ) -> Result<(String, String), AuthError> {
        let main_config = MainConfigFactory::get_config();
        let has_id_token = token_response.id_token
            .as_ref()
            .map(|token| !token.trim().is_empty())
            .unwrap_or(false);
        let identity_token = token_response.id_token
            .as_ref()
            .map(|token| token.as_str())
            .filter(|token| !token.trim().is_empty())
            .unwrap_or(token_response.access_token.as_str());
        let identity_audience = if has_id_token {
            super::keycloak_identity_token_audience(&main_config.oiclientid)
        } else {
            super::keycloak_access_token_audience(&main_config.oiclientid)
        };

        let jwt_result = {
            let jwt_manager = lock_manager();
            jwt_manager.keycloak_verifier.verify(identity_token, &identity_audience)
        };
        let _token_data = match jwt_result {
            Ok(token_data) => token_data,
            Err(err) => {
                RemoveToken(session_token);
                return Err(
                    AuthError::OtherError(
                        format!("Keycloak identity token decode error after refresh: {:?}", err)
                    )
                );
            }
        };

        let keycloak_token_data = (
            {
                let jwtManager = lock_manager();
                jwtManager.keycloak_access_token_data(
                    &token_response.access_token,
                    &main_config.oiclientid
                )
            }
        ).ok_or(AuthError::InvalidToken)?;

        let has_valid_user_group = {
            let jwtManager = lock_manager();
            jwtManager.HasValidUserGroup(&keycloak_token_data, &main_config.oiusergroupkeys)
        };

        if !has_valid_user_group {
            RemoveToken(session_token);
            return Err(AuthError::Forbidden);
        }

        persist_refreshed_token(
            session_token,
            identity_audience,
            identity_token.to_string(),
            IdentitySource::Keycloak,
            token_response,
            refresh_context
        )
    }

    fn persist_refreshed_token(
        session_token: &str,
        resource: String,
        identity_token: String,
        identity_source: IdentitySource,
        token_response: &TokenResponse,
        refresh_context: &super::RefreshTokenContext
    ) -> Result<(String, String), AuthError> {
        let refresh_token = token_response.refresh_token
            .clone()
            .or(Some(refresh_context.refresh_token.clone()));

        let refresh_token_expires_at = token_response.refresh_expires_in
            .and_then(|expires_in| super::expires_at_from_now(Some(expires_in)))
            .or(refresh_context.refresh_token_expires_at);

        let stored_token = super::StoredToken {
            resource,
            id_token: identity_token,
            identity_source,
            keycloak_access_token: token_response.access_token.clone(),
            refresh_token,
            access_token_expires_at: super::expires_at_from_now(Some(token_response.expires_in)),
            refresh_token_expires_at,
            session_expires_at: Utc::now().timestamp() +
            MainConfigFactory::get_config().cookieExpireSeconds,
        };

        let result = {
            let mut jwtManager = lock_manager();
            jwtManager.replaceToken(session_token, stored_token);
            jwtManager.getIdentityToken(session_token).map(|(resource, token, _)| (resource, token))
        };

        result.ok_or(AuthError::TokenExpired)
    }

    pub(crate) fn RemoveToken(session_token: &str) -> bool {
        let mut jwtManager = lock_manager();
        jwtManager.removeToken(session_token)
    }

    pub(crate) fn Logout(cookies: &CookieJar<'_>) -> bool {
        let mut jwtManager = lock_manager();
        jwtManager.logout(cookies)
    }

    pub(crate) fn CreateUserFirstLastName(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> (String, String) {
        let jwtManager = lock_manager();
        jwtManager.CreateUserFirstLastName(jwt, userkeys)
    }

    pub(crate) fn GetUserIdentifier(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> String {
        let jwtManager = lock_manager();
        jwtManager.CreateIdentifier(jwt, userkeys)
    }

    pub(crate) fn GetIdentityToken(
        session_token: &str
    ) -> Option<(String, String, IdentitySource)> {
        let mut jwt_manager = lock_manager();
        jwt_manager.getIdentityToken(session_token)
    }

    pub(crate) fn GetKeycloakAccessToken(session_token: &str) -> Option<String> {
        let mut jwt_manager = lock_manager();
        jwt_manager.getKeycloakAccessToken(session_token)
    }

    pub(crate) fn ValidateIdentityToken(
        token: &str,
        audience: &str,
        identity_source: IdentitySource
    ) -> Result<TokenData<HashMap<String, serde_json::Value>>, ErrorKind> {
        let jwt_manager = lock_manager();
        match identity_source {
            IdentitySource::LdapBoundary => jwt_manager.ldap_token_data(token, audience),
            IdentitySource::Keycloak => jwt_manager.keycloak_verifier.verify(token, audience),
            IdentitySource::Auto => Err(ErrorKind::InvalidToken),
        }
    }

    pub(crate) fn ValidateKeycloakAccessToken(
        token: &str,
        default_audience: &str
    ) -> Result<TokenData<HashMap<String, serde_json::Value>>, ErrorKind> {
        let audience = super::keycloak_access_token_audience(default_audience);
        let jwt_manager = lock_manager();
        jwt_manager.keycloak_verifier.verify(token, &audience)
    }

    pub(crate) fn ExtractUserGroups(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str
    ) -> Vec<String> {
        let jwtManager = lock_manager();
        jwtManager.ExtractUserGroups(jwt, usergroupkeys)
    }

    pub(crate) fn HasValidUserGroup(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str
    ) -> bool {
        let jwtManager = lock_manager();
        jwtManager.HasValidUserGroup(jwt, usergroupkeys)
    }
}
