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
//! - [`AuthenticateTokenFactory::GetOiPublicKey`] — Returns the cached OpenID Connect public key.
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
//! - [`getKeycloakTokenData`] — Decodes and parses a Keycloak JWT payload without signature verification.
//! - [`normalize_group_name`] — Normalizes a group name for case-insensitive, path-insensitive comparison.
use base64::Engine;
use chrono::{ Duration, Utc };
use dyn_fmt::AsStrFormatExt;
use jsonwebtoken::{ Algorithm, Header, TokenData };
use rocket::{ http::{ Cookie, CookieJar, SameSite }, time::OffsetDateTime };
use serde::Deserialize;
use serde_json::Value;
use std::{ collections::HashMap, env, path::PathBuf };
use uuid::Uuid;
use Common::{
    Helper::Functions::DecodeBase64,
    Interfaces::IAuthorize::IAuthorize,
    Net::{ AUTHORIZATION_BEARER_HEADER, JSON_HEADER },
    User::{ SID_TOKEN, UserAuthManager::UserAuthManager },
};
use Entities::Data::UserCore::UserCore;
use Infrastructure::MainSetup::MainConfigFactory;
use rand::TryRngCore;

use crate::ApiHelper::RequestGuards::IdentitySource;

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
    oiconfig: Value,
    oipublickey: String,
    tokens: HashMap<String, StoredToken>,
}

#[allow(unused)]
#[derive(Debug, Clone)]
struct StoredToken {
    resource: String,
    id_token: String,
    keycloak_access_token: String,
    refresh_token: Option<String>,
    access_token_expires_at: Option<i64>,
    refresh_token_expires_at: Option<i64>,
}

#[derive(Debug, Clone)]
struct RefreshTokenContext {
    refresh_token: String,
    refresh_token_expires_at: Option<i64>,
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
    let mut rnd = rand::rngs::OsRng::default();
    let _ = rnd.try_fill_bytes(&mut bytes)?;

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

fn keycloak_claims_value_to_hashmap(
    value: Value,
    header: Header
) -> Result<TokenData<HashMap<String, Value>>, String> {
    match value {
        // Fall 1: Es ist bereits ein echtes JSON-Objekt
        Value::Object(map) =>
            Ok(TokenData {
                header,
                claims: map.into_iter().collect(),
            }),

        // Fall 2: Es ist ein String, der JSON enthält
        Value::String(json_string) => {
            let t = serde_json
                ::from_str::<HashMap<String, Value>>(&json_string)
                .map_err(|err| {
                    format!("Keycloak claims are stored as string, but cannot be parsed as JSON object: {}", err)
                })?;
            Ok(TokenData {
                header,
                claims: t,
            })
        }

        // Alles andere ist falsch
        other =>
            Err(
                format!(
                    "Expected Keycloak claims as JSON object or JSON string object, got: {}",
                    json_value_type(&other)
                )
            ),
    }
}

fn json_value_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub(crate) fn normalize_group_name(group: &str) -> String {
    group.trim().trim_start_matches('/').to_lowercase()
}

pub(crate) fn getKeycloakTokenData(kc_token: &str) -> Option<TokenData<HashMap<String, Value>>> {
    let encoded_part = match kc_token.split('.').nth(1) {
        Some(encoded_part) => encoded_part.to_string(),
        None => {
            Common::Logging::Logger::Log::Dump(
                "Keycloak access token does not contain a JWT payload part.",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[]
            );
            return None;
        }
    };

    let decoded = match DecodeBase64(&encoded_part) {
        Ok(decoded) => decoded,
        Err(err) => {
            Common::Logging::Logger::Log::Dump(
                "Keycloak access token payload base64 decode error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&format!("{:?}", err)]
            );
            return None;
        }
    };

    let claims_value = match serde_json::from_slice::<Value>(&decoded) {
        Ok(value) => value,
        Err(err) => {
            Common::Logging::Logger::Log::Dump(
                "Keycloak access token payload JSON parse error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&format!("{:?}", err)]
            );
            return None;
        }
    };

    let header = Header::new(Algorithm::RS256);
    match keycloak_claims_value_to_hashmap(claims_value, header) {
        Ok(token_data) => Some(token_data),
        Err(err) => {
            Common::Logging::Logger::Log::Dump(
                "Keycloak claims parsing error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&err]
            );
            None
        }
    }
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
        let user_name = claim_as_string_with_default(jwt, &params, 1, "preferred_username");
        let first_name = claim_as_string_with_default(jwt, &params, 2, "given_name");
        let last_name = claim_as_string_with_default(jwt, &params, 3, "family_name");

        let user = UserCore {
            id: Uuid::new_v4().to_string(),
            user_id,
            user_name,
            first_name,
            last_name,
            api_key: None,
        };

        serde_json::to_string(&user).unwrap()
    }

    fn CreateIdentifier(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> String {
        let params: Vec<&str> = userkeys.split(';').collect();
        let userid = claim_as_string_with_default(jwt, &params, 0, "sub");
        let username = claim_as_string_with_default(jwt, &params, 1, "preferred_username");
        let username = if username.is_empty() { userid.clone() } else { username };

        format!("{},{}", username, userid)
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

    async fn saveOiPublicKey(&mut self, path: &PathBuf, header: &str, keys: (&str, &str)) -> bool {
        let endpoint = self.oiconfig[keys.0].as_str().unwrap().to_string();
        let valueOption = super::get_oi_endpoint::<Value>(path, header, "", &endpoint).await;
        let result = if let Some(json) = valueOption {
            let object = json.as_object().unwrap();
            let foundOuter = object
                .iter()
                .enumerate()
                .find(|s| {
                    let arr = s.1.1.as_array().unwrap().clone();
                    let foundInner = arr
                        .iter()
                        .enumerate()
                        .find(|t| {
                            let object = t.1.as_object().unwrap();
                            object.contains_key(keys.1) && object[keys.1].is_array()
                        });
                    let result = foundInner.is_some();
                    if result {
                        let object = foundInner.unwrap().1.as_object().unwrap();
                        let x5cArray = object[keys.1].as_array().unwrap().clone();
                        let x5c = x5cArray.first().unwrap().as_str().unwrap();
                        self.oipublickey = x5c.to_string();
                    }
                    result
                });

            foundOuter.is_some()
        } else {
            false
        };

        result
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
            claim_as_string_with_default(jwt, &params, 2, "given_name"),
            claim_as_string_with_default(jwt, &params, 3, "family_name"),
        )
    }

    async fn saveOiConfig(&mut self, path: &PathBuf, header: &str, endpoint: &str) -> bool {
        let result = super::get_oi_endpoint::<Value>(path, header, "", endpoint).await;
        if let Some(oiconfig) = result.as_ref() {
            self.oiconfig = oiconfig.clone();
        }
        !self.oiconfig.is_null()
    }

    fn keycloak_access_token_data(
        &self,
        kc_token: &str,
        default_audience: &str
    ) -> Option<TokenData<HashMap<String, Value>>> {
        let audience = keycloak_access_token_audience(default_audience);
        let keycloakJwtResult = getKeycloakTokenData(kc_token);
        keycloakJwtResult.and_then(|jwt| {
            let aud_claim = jwt.claims.get("aud");
            match aud_claim {
                Some(Value::String(aud)) if aud == &audience => Some(jwt),
                Some(Value::Array(aud_array)) if
                    aud_array.iter().any(|v| v.as_str() == Some(&audience))
                => Some(jwt),
                _ => {
                    let found_audience = aud_claim
                        .map(|value| value.to_string())
                        .unwrap_or("null".to_string());

                    Common::Logging::Logger::Log::Dump(
                        "Keycloak access token audience mismatch. Expected: {}, Found: {}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Error,
                        &[&audience, &found_audience]
                    );
                    None
                }
            }
        })
    }

    fn create_authenticated_session(
        &mut self,
        user_token_data: &TokenData<HashMap<String, Value>>,
        resource: &str,
        identity_token: &str,
        kc_token: &str,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String
    ) -> Option<Cookie<'static>> {
        let mainConfig = MainConfigFactory::getConfig();

        let keycloak_token_data = self.keycloak_access_token_data(
            kc_token,
            &mainConfig.oiclientid
        )?;
        if !self.HasValidUserGroup(&keycloak_token_data, &mainConfig.oiusergroupkeys) {
            Common::Logging::Logger::Log::Dump(
                "Authorization error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&"No valid user group found in Keycloak token".to_string()]
            );
            return None;
        }

        let sid = sid_from_claim(user_token_data, &mainConfig.oisidkey);
        let session_token = create_session_id()
            .ok()
            .or(sid)
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        let userAsJson = self.CreateUserObject(user_token_data, &mainConfig.oiuserkeys);
        let userident = self.CreateIdentifier(user_token_data, &mainConfig.oiuserkeys);

        let firstlastName = self.CreateUserFirstLastName(user_token_data, &mainConfig.oiuserkeys);
        *firstname = firstlastName.0.to_string();
        *lastname = firstlastName.1.to_string();

        let persistingResult = crate::ApiHelper::ApiCalls::processPersistUser(
            &userident,
            &userAsJson,
            false
        );

        if let Err(err) = persistingResult {
            Common::Logging::Logger::Log::Dump(
                "Authorization error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&err.userMessage]
            );
            return None;
        }

        let stored_token = StoredToken {
            resource: resource.to_string(),
            id_token: identity_token.to_string(),
            keycloak_access_token: kc_token.to_string(),
            refresh_token: kc_refresh_token.map(|token| token.to_string()),
            access_token_expires_at: expires_at_from_now(kc_access_token_expires_in),
            refresh_token_expires_at: expires_at_from_now(kc_refresh_token_expires_in),
        };

        if !self.addToken(&session_token, stored_token) {
            return None;
        }

        let params: Vec<&str> = mainConfig.oiuserkeys.split(';').collect();
        let username_for_log = claim_as_string_with_default(
            user_token_data,
            &params,
            1,
            "preferred_username"
        );

        Common::Logging::Logger::Log::Dump(
            "User login: {}",
            Common::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Info,
            &[&format!("\x1b[31m{}\x1b[0m", username_for_log)]
        );

        let expire = Utc::now() + Duration::seconds(mainConfig.cookieExpireSeconds);
        let d_offset = OffsetDateTime::from_unix_timestamp(expire.timestamp()).ok();
        Some(
            rocket::http::Cookie
                ::build(rocket::http::Cookie::new(SID_TOKEN, session_token))
                .same_site(SameSite::Lax)
                .domain(mainConfig.domain.clone().unwrap_or("localhost".to_string()))
                .secure(mainConfig.secureCookie)
                .http_only(mainConfig.httpOnlyCookie)
                .expires(d_offset)
                .build()
        )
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
    ) -> Option<Cookie<'static>> {
        let result = super::get_oi_endpoint::<LdapToken>(
            path,
            "",
            &AUTHORIZATION_BEARER_HEADER.format(&[&kc_token]),
            super::AuthHelper::AuthHelper::ldaptokenurl().as_str()
        ).await;

        let ldap_token = result.as_ref()?;
        let ld_token = &ldap_token.id_token;

        let jwtResult = UserAuthManager::decoder(ld_token, &ldap_token.resource, &self.oipublickey);
        match jwtResult.as_ref() {
            Ok(token_data) =>
                self.create_authenticated_session(
                    token_data,
                    &ldap_token.resource,
                    ld_token,
                    kc_token,
                    kc_refresh_token,
                    kc_access_token_expires_in,
                    kc_refresh_token_expires_in,
                    firstname,
                    lastname
                ),
            Err(err) => {
                Common::Logging::Logger::Log::Dump(
                    "JWT decode error from LDAP boundary token: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&format!("{:?}", err)]
                );
                None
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
    ) -> Option<Cookie<'static>> {
        let mainConfig = MainConfigFactory::getConfig();
        let identity_token = kc_id_token
            .map(|token| token.as_str())
            .filter(|token| !token.trim().is_empty())
            .unwrap_or(kc_token);
        let identity_audience = keycloak_identity_token_audience(&mainConfig.oiclientid);
        let jwtResult = self.keycloak_access_token_data(kc_token, &mainConfig.oiclientid);

        match jwtResult.as_ref() {
            Some(token_data) =>
                self.create_authenticated_session(
                    token_data,
                    &identity_audience,
                    identity_token,
                    kc_token,
                    kc_refresh_token,
                    kc_access_token_expires_in,
                    kc_refresh_token_expires_in,
                    firstname,
                    lastname
                ),
            None => {
                Common::Logging::Logger::Log::Dump(
                    "Keycloak identity invalid token decode",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[]
                );
                None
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
    ) -> Option<Cookie<'static>> {
        let mainConfig = MainConfigFactory::getConfig();

        if
            self.saveOiConfig(
                path,
                JSON_HEADER,
                super::AuthHelper::AuthHelper::configurl().as_str()
            ).await
        {
            let keys = mainConfig.oisecretkeys.split_once(';').unwrap();
            if self.saveOiPublicKey(path, JSON_HEADER, keys).await {
                Common::Logging::Logger::Log::Dump(
                    "Public key: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Debug,
                    &[&format!("\x1b[34m{}\x1b[0m", self.oipublickey)]
                );
            }
        }

        match IdentitySource::from_configuration(&mainConfig) {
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
                    .or_else(|| {
                        Common::Logging::Logger::Log::Dump(
                            "LDAP boundary did not create a session. Falling back to direct Keycloak identity mode.",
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
        let mut result = false;

        let cookie = cookies.get(SID_TOKEN);
        if let Some(cookie) = cookie {
            let session_token = cookie.value();
            result = self.removeToken(&session_token);
            cookies.remove(SID_TOKEN);
        }

        result
    }

    fn addToken(&mut self, session_token: &str, token: StoredToken) -> bool {
        if !self.tokens.contains_key(session_token) {
            self.tokens.insert(session_token.to_string(), token);
        }

        let result = self.tokens.contains_key(session_token);
        result
    }

    fn replaceToken(&mut self, session_token: &str, token: StoredToken) -> bool {
        self.tokens.insert(session_token.to_string(), token);
        self.tokens.contains_key(session_token)
    }

    fn removeToken(&mut self, session_token: &str) -> bool {
        if self.tokens.contains_key(session_token) {
            self.tokens.remove(session_token);
        }

        let result = !self.tokens.contains_key(session_token);
        result
    }

    fn getLdapToken(&self, session_token: &str) -> Option<(String, String)> {
        self.tokens
            .get(session_token)
            .map(|token| { (token.resource.clone(), token.id_token.clone()) })
    }

    fn getKeycloakAccessToken(&self, session_token: &str) -> Option<String> {
        self.tokens.get(session_token).map(|token| token.keycloak_access_token.clone())
    }

    fn getRefreshContext(&self, session_token: &str) -> Option<RefreshTokenContext> {
        self.tokens.get(session_token).and_then(|token| {
            token.refresh_token.as_ref().map(|refresh_token| RefreshTokenContext {
                refresh_token: refresh_token.clone(),
                refresh_token_expires_at: token.refresh_token_expires_at,
            })
        })
    }
}

pub(crate) mod AuthenticateTokenFactory {
    use crate::ApiHelper::RequestGuards::{
        AuthError,
        AuthHelper::AuthHelper::TokenResponse,
        get_oi_endpoint,
    };
    use chrono::Utc;
    use dyn_fmt::AsStrFormatExt;
    use jsonwebtoken::TokenData;
    use rocket::http::{ Cookie, CookieJar };
    use std::{ collections::HashMap, path::PathBuf, sync::{ Mutex, OnceLock } };
    use Common::{
        Interfaces::IAuthorize::IAuthorize,
        Net::AUTHORIZATION_BEARER_HEADER,
        User::UserAuthManager::UserAuthManager,
    };
    use Infrastructure::MainSetup::MainConfigFactory;

    pub(crate) struct SingletonReader {
        pub inner: Mutex<super::AuthenticateManager>,
    }

    ///Function to create the singelton for the configuration
    ///
    /// # Arguemnts
    ///
    /// * `contents` - as `String` that is the content of the configuration-file
    ///
    /// # Return
    ///
    /// * `getInstance`
    fn getInstance() -> &'static SingletonReader {
        static INSTANCE: OnceLock<SingletonReader> = OnceLock::new();
        INSTANCE.get_or_init(|| SingletonReader {
            inner: Mutex::new(super::AuthenticateManager::default()),
        })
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
    ) -> Option<Cookie<'static>> {
        let path = path.clone();
        let token = token.to_string();
        let id_token = id_token.cloned();
        let refresh_token = refresh_token.cloned();
        let handle = rocket::tokio::runtime::Handle::current();

        let result = rocket::tokio::task
            ::spawn_blocking(move || {
                handle.block_on(async move {
                    let s = getInstance();
                    let mut jwt_manager = s.inner.lock().unwrap();

                    let mut local_firstname = String::default();
                    let mut local_lastname = String::default();

                    let cookie = jwt_manager.authenticate(
                        &path,
                        &token,
                        id_token.as_ref(),
                        refresh_token.as_ref(),
                        access_token_expires_in,
                        refresh_token_expires_in,
                        &mut local_firstname,
                        &mut local_lastname
                    ).await;

                    cookie.map(|cookie| (cookie, local_firstname, local_lastname))
                })
            }).await
            .ok()
            .flatten();

        match result {
            Some((cookie, local_firstname, local_lastname)) => {
                *firstname = local_firstname;
                *lastname = local_lastname;
                Some(cookie)
            }
            None => None,
        }
    }

    pub(crate) async fn Refresh(
        path: &PathBuf,
        session_token: &str
    ) -> Result<(String, String), AuthError> {
        let refresh_context = (
            {
                let s = getInstance();
                let jwtManager = s.inner.lock().unwrap();
                jwtManager.getRefreshContext(session_token)
            }
        ).ok_or(AuthError::TokenExpired)?;

        if let Some(refresh_expires_at) = refresh_context.refresh_token_expires_at {
            if Utc::now().timestamp() >= refresh_expires_at {
                RemoveToken(session_token);
                return Err(AuthError::TokenExpired);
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

        let main_config = MainConfigFactory::getConfig();
        match super::IdentitySource::from_configuration(&main_config) {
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
                match
                    refresh_with_ldap_boundary(
                        path,
                        session_token,
                        &token_response,
                        &refresh_context
                    ).await
                {
                    Ok(result) => Ok(result),
                    Err(err) => {
                        Common::Logging::Logger::Log::Dump(
                            "LDAP boundary refresh failed ({}). Falling back to direct Keycloak identity refresh.",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Warn,
                            &[&format!("{:?}", err)]
                        );
                        refresh_with_keycloak_identity(
                            session_token,
                            &token_response,
                            &refresh_context
                        ).await
                    }
                }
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

        let main_config = MainConfigFactory::getConfig();
        let public_key = GetOiPublicKey();
        let jwtResult = UserAuthManager::decoder(
            &ldap_token.id_token,
            &ldap_token.resource,
            &public_key
        );

        let _token_data = match jwtResult {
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
                let s = getInstance();
                let jwtManager = s.inner.lock().unwrap();
                jwtManager.keycloak_access_token_data(
                    &token_response.access_token,
                    &main_config.oiclientid
                )
            }
        ).ok_or(AuthError::InvalidToken)?;

        let has_valid_user_group = {
            let s = getInstance();
            let jwtManager = s.inner.lock().unwrap();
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
            token_response,
            refresh_context
        )
    }

    async fn refresh_with_keycloak_identity(
        session_token: &str,
        token_response: &TokenResponse,
        refresh_context: &super::RefreshTokenContext
    ) -> Result<(String, String), AuthError> {
        let main_config = MainConfigFactory::getConfig();
        let public_key = GetOiPublicKey();
        let identity_token = token_response.id_token
            .as_ref()
            .map(|token| token.as_str())
            .filter(|token| !token.trim().is_empty())
            .unwrap_or(token_response.access_token.as_str());
        let identity_audience = super::keycloak_identity_token_audience(&main_config.oiclientid);

        let jwtResult = UserAuthManager::decoder(identity_token, &identity_audience, &public_key);
        let _token_data = match jwtResult {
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
                let s = getInstance();
                let jwtManager = s.inner.lock().unwrap();
                jwtManager.keycloak_access_token_data(
                    &token_response.access_token,
                    &main_config.oiclientid
                )
            }
        ).ok_or(AuthError::InvalidToken)?;

        let has_valid_user_group = {
            let s = getInstance();
            let jwtManager = s.inner.lock().unwrap();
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
            token_response,
            refresh_context
        )
    }

    fn persist_refreshed_token(
        session_token: &str,
        resource: String,
        identity_token: String,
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
            keycloak_access_token: token_response.access_token.clone(),
            refresh_token,
            access_token_expires_at: super::expires_at_from_now(Some(token_response.expires_in)),
            refresh_token_expires_at,
        };

        let result = {
            let s = getInstance();
            let mut jwtManager = s.inner.lock().unwrap();
            jwtManager.replaceToken(session_token, stored_token);
            jwtManager.getLdapToken(session_token)
        };

        result.ok_or(AuthError::TokenExpired)
    }

    pub(crate) fn RemoveToken(session_token: &str) -> bool {
        let s = getInstance();
        let mut jwtManager = s.inner.lock().unwrap();
        jwtManager.removeToken(session_token)
    }

    pub(crate) fn Logout(cookies: &CookieJar<'_>) -> bool {
        let s = getInstance();
        let mut jwtManager = s.inner.lock().unwrap();
        jwtManager.logout(cookies)
    }

    pub(crate) fn CreateUserFirstLastName(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> (String, String) {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.CreateUserFirstLastName(jwt, userkeys)
    }

    pub(crate) fn GetUserIdentifier(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> String {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.CreateIdentifier(jwt, userkeys)
    }

    pub(crate) fn GetLdapAccessToken(session_token: &str) -> Option<(String, String)> {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.getLdapToken(session_token)
    }

    pub(crate) fn GetKeycloakAccessToken(session_token: &str) -> Option<String> {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.getKeycloakAccessToken(session_token)
    }

    pub(crate) fn ExtractUserGroups(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str
    ) -> Vec<String> {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.ExtractUserGroups(jwt, usergroupkeys)
    }

    pub(crate) fn HasValidUserGroup(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str
    ) -> bool {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.HasValidUserGroup(jwt, usergroupkeys)
    }

    pub(crate) fn GetOiPublicKey() -> String {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.oipublickey.clone()
    }
}
