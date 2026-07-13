use base64::Engine;
/// # Authentication Manager Module
///
/// Handles JWT token validation, user authentication, and session management for OpenID Connect (OIDC)
/// and Keycloak integration. This module provides secure token storage, refresh token handling, and user
/// group validation.
///
/// ## Key Components
///
/// ### Structs
///
/// - `LdapToken`: Deserializes LDAP/Keycloak token responses containing access tokens, refresh tokens,
///   and expiration information.
/// - `AuthenticateManager`: Core authentication manager maintaining token storage and OIDC configuration.
/// - `StoredToken`: Encapsulates stored authentication tokens including resource info, ID tokens,
///   access tokens, and expiration timestamps.
/// - `RefreshTokenContext`: Contains refresh token and its expiration information for token renewal.
///
/// ### Helper Functions
///
/// - `expires_at_from_now()`: Calculates absolute expiration timestamp from relative seconds.
/// - `configured_group_claim()`: Extracts the configured group claim name from user preferences.
/// - `string_values_from_claim()`: Converts JWT claims (array or string) to string vector.
/// - `keycloak_claims_value_to_hashmap()`: Converts Keycloak claims (JSON object or string) to HashMap.
/// - `json_value_type()`: Returns string representation of JSON value type.
/// - `normalize_group_name()`: Normalizes user group names by trimming and lowercasing.
/// - `getKeycloakTokenData()`: Extracts and decodes JWT claims from Keycloak token payload.
///
/// ## IAuthorize Implementation
///
/// Implements trait methods for extracting user information from JWT tokens:
/// - `GetSid()`: Extracts session ID from token
/// - `CreateUserObject()`: Creates UserCore JSON from token claims
/// - `CreateIdentifier()`: Generates user identifier
/// - `HasValidUserGroup()`: Validates user membership in allowed groups
/// - `saveOiPublicKey()`: Retrieves and stores OIDC public key
///
/// ## AuthenticateTokenFactory Module
///
/// Singleton factory providing thread-safe access to AuthenticateManager for:
/// - User authentication with token creation
/// - Token refresh with validation
/// - Token removal and logout operations
/// - User information extraction
/// - Public key retrieval
///
/// ## Security Features
///
/// - Thread-safe singleton pattern using `OnceLock<Mutex<>>`
/// - JWT signature validation with RS256 algorithm
/// - Token expiration checking and enforcement
/// - User group authorization validation
/// - Secure cookie configuration (HttpOnly, Secure, SameSite)
/// - Session token management with refresh capabilities
use chrono::{ Duration, Utc };
use dyn_fmt::AsStrFormatExt;
use jsonwebtoken::{ Algorithm, Header, TokenData };
use rocket::{ http::{ Cookie, CookieJar, SameSite }, time::OffsetDateTime };
use serde::Deserialize;
use serde_json::{ Value, json };
use std::{ collections::HashMap, path::PathBuf };
use uuid::Uuid;
use Common::{
    Helper::Functions::{ DecodeBase64, to_static_str },
    Interfaces::IAuthorize::IAuthorize,
    Net::BlockingSecureHttp::AUTHORIZATION_BEARER_HEADER,
    User::{ SID_TOKEN, UserAuthManager::UserAuthManager },
};
use Entities::Data::UserCore::UserCore;
use Infrastructure::MainSetup::MainConfigFactory;
use rand::TryRngCore;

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

#[derive(Debug, Default)]
struct AuthenticateManager {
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
    let encoded_part = kc_token.split('.').nth(1).unwrap().to_string();

    let keycloakJwtResult = DecodeBase64(&encoded_part)
        .map(|decoded| {
            let json = String::from_utf8_lossy(&decoded).to_string();
            let claims_value = json!(json);
            let header = Header::new(Algorithm::RS256);
            keycloak_claims_value_to_hashmap(claims_value, header)
        })
        .unwrap();

    match keycloakJwtResult {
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
        let sessionId = jwt.claims[sidkey].as_str().unwrap().to_string();
        sessionId
    }

    fn CreateUserObject(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str
    ) -> String {
        let params: Vec<&str> = userkeys.split(';').collect();
        let user = UserCore {
            id: Uuid::new_v4().to_string(),
            user_id: jwt.claims[params[0]].as_str().unwrap().to_string(),
            user_name: jwt.claims[params[1]].as_str().unwrap().to_string(),
            first_name: jwt.claims[params[2]].as_str().unwrap().to_string(),
            last_name: jwt.claims[params[3]].as_str().unwrap().to_string(),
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
        let userid = jwt.claims[params[0]].as_str().unwrap();
        let username = jwt.claims[params[1]].as_str().unwrap();

        format!("{},{}", username, userid)
    }

    fn HasValidUserGroup(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str
    ) -> bool {
        let allowed_groups = usergroupkeys
            .split(';')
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

    fn saveOiPublicKey(&mut self, path: &PathBuf, header: &str, keys: (&str, &str)) -> bool {
        let endpoint = self.oiconfig[keys.0].as_str().unwrap().to_string();
        let valueOption = super::sync_get_oi_endpoint::<Value>(path, header, "", &endpoint);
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
    ) -> (&'static str, &'static str) {
        let params: Vec<&str> = userkeys.split(';').collect();
        (
            to_static_str(jwt.claims[params[2]].as_str().unwrap().to_string()),
            to_static_str(jwt.claims[params[3]].as_str().unwrap().to_string()),
        )
    }

    fn saveOiConfig(&mut self, path: &PathBuf, header: &str, endpoint: &str) -> bool {
        let result = super::sync_get_oi_endpoint::<Value>(path, header, "", endpoint);
        if let Some(oiconfig) = result.as_ref() {
            self.oiconfig = oiconfig.clone();
        }
        !self.oiconfig.is_null()
    }

    fn authenticate(
        &mut self,
        path: &PathBuf,
        kc_token: &str,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String
    ) -> Option<Cookie<'static>> {
        let mut cookie_value = None;
        let mainConfig = MainConfigFactory::getConfig();

        if
            self.saveOiConfig(
                path,
                Common::Net::BlockingSecureHttp::JSON_HEADER,
                super::AuthHelper::AuthHelper::configurl().as_str()
            )
        {
            let keys = mainConfig.oisecretkeys.split_once(';').unwrap();
            if self.saveOiPublicKey(path, Common::Net::BlockingSecureHttp::JSON_HEADER, keys) {
                Common::Logging::Logger::Log::Dump(
                    "Public key: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Debug,
                    &[&format!("\x1b[34m{}\x1b[0m", self.oipublickey)]
                );
            }
        }

        let result = super::sync_get_oi_endpoint::<LdapToken>(
            path,
            "",
            &AUTHORIZATION_BEARER_HEADER.format(&[&kc_token]),
            super::AuthHelper::AuthHelper::ldaptokenurl().as_str()
        );

        if let Some(ldap_token) = result.as_ref() {
            let ref ld_token = ldap_token.id_token;

            let jwtResult = UserAuthManager::decoder(
                ld_token,
                &ldap_token.resource,
                &self.oipublickey
            );
            if let Ok(token_data) = jwtResult.as_ref() {
                let sid = self.GetSid(token_data, &mainConfig.oisidkey);
                let userAsJson = self.CreateUserObject(token_data, &mainConfig.oiuserkeys);
                let userident = self.CreateIdentifier(token_data, &mainConfig.oiuserkeys);

                let firstlastName = self.CreateUserFirstLastName(
                    &token_data,
                    &mainConfig.oiuserkeys
                );

                *firstname = firstlastName.0.to_string();
                *lastname = firstlastName.1.to_string();

                let session_token = match create_session_id().ok() {
                    Some(created_session_id) => created_session_id,
                    None => sid,
                };

                let expire = Utc::now() + Duration::seconds(mainConfig.cookieExpireSeconds);
                let d_offset = OffsetDateTime::from_unix_timestamp(expire.timestamp()).ok();
                let cookie = rocket::http::Cookie
                    ::build(rocket::http::Cookie::new(SID_TOKEN, session_token.clone()))
                    .same_site(SameSite::Lax)
                    .domain(mainConfig.domain.unwrap_or("localhost".to_string()))
                    .secure(mainConfig.secureCookie)
                    .http_only(mainConfig.httpOnlyCookie)
                    .expires(d_offset)
                    .build();

                cookie_value = Some(cookie);

                let keycloakJwtResult = getKeycloakTokenData(kc_token);
                let mut result = match keycloakJwtResult.as_ref() {
                    Some(keycloak_token_data) =>
                        self.HasValidUserGroup(keycloak_token_data, &mainConfig.oiusergroupkeys),
                    None => false,
                };

                if !result {
                    cookie_value = None;
                }

                if result {
                    let persistingResult = crate::ApiHelper::ApiCalls::processPersistUser(
                        &userident,
                        &userAsJson,
                        false
                    );

                    result = persistingResult.is_ok();
                    if !result {
                        Common::Logging::Logger::Log::Dump(
                            "Authorization error: {}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Error,
                            &[&persistingResult.err().unwrap().userMessage]
                        );
                    }
                    let stored_token = StoredToken {
                        resource: ldap_token.resource.clone(),
                        id_token: ld_token.to_string(),
                        keycloak_access_token: kc_token.to_string(),
                        refresh_token: kc_refresh_token.map(|token| token.to_string()),
                        access_token_expires_at: expires_at_from_now(kc_access_token_expires_in),
                        refresh_token_expires_at: expires_at_from_now(kc_refresh_token_expires_in),
                    };

                    result = result && self.addToken(&session_token, stored_token);
                    if result {
                        let params: Vec<&str> = mainConfig.oiuserkeys.split(';').collect();
                        Common::Logging::Logger::Log::Dump(
                            "User login: {}",
                            Common::Logging::LogConstants::LOGGERDEF,
                            log::LevelFilter::Info,
                            &[
                                &format!(
                                    "\x1b[31m{}\x1b[0m",
                                    token_data.claims[params[1]].as_str().unwrap()
                                ),
                            ]
                        );
                    }
                } else {
                    Common::Logging::Logger::Log::Dump(
                        "Authorization error: {}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Error,
                        &[&"No valid user group found".to_string()]
                    );

                    //self.logout(ld_token, cookies, audienceId);
                }
            } else {
                Common::Logging::Logger::Log::Dump(
                    "JWT decode error: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&format!("{:?}", jwtResult.err().unwrap())]
                );
            }
        }

        cookie_value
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
    use crate::ApiHelper::RequestGuards::{ AuthError, get_oi_endpoint };
    use chrono::Utc;
    use dyn_fmt::AsStrFormatExt;
    use jsonwebtoken::TokenData;
    use rocket::http::{ Cookie, CookieJar };
    use std::{ collections::HashMap, path::PathBuf, sync::{ Mutex, OnceLock } };
    use Common::{
        Interfaces::IAuthorize::IAuthorize,
        Net::BlockingSecureHttp::AUTHORIZATION_BEARER_HEADER,
        User::UserAuthManager::UserAuthManager,
    };
    use Infrastructure::MainSetup::MainConfigFactory;

    struct SingletonReader {
        inner: Mutex<super::AuthenticateManager>,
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

    pub(crate) fn Authenticate(
        path: &PathBuf,
        token: &str,
        refresh_token: Option<&String>,
        access_token_expires_in: Option<u64>,
        refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String
    ) -> Option<Cookie<'static>> {
        let s = getInstance();
        let mut jwtManager = s.inner.lock().unwrap();
        jwtManager.authenticate(
            path,
            token,
            refresh_token,
            access_token_expires_in,
            refresh_token_expires_in,
            firstname,
            lastname
        )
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

        let keycloak_token_data = match
            UserAuthManager::decoder(
                &token_response.access_token,
                &main_config.oiclientid,
                &public_key
            )
        {
            Ok(token_data) => token_data,
            Err(err) => {
                RemoveToken(session_token);
                return Err(
                    AuthError::OtherError(
                        format!("Keycloak access token decode error after refresh: {:?}", err)
                    )
                );
            }
        };

        let has_valid_user_group = {
            let s = getInstance();
            let jwtManager = s.inner.lock().unwrap();
            jwtManager.HasValidUserGroup(&keycloak_token_data, &main_config.oiusergroupkeys)
        };

        if !has_valid_user_group {
            RemoveToken(session_token);
            return Err(AuthError::Forbidden);
        }

        let refresh_token = token_response.refresh_token
            .clone()
            .or(Some(refresh_context.refresh_token.clone()));

        let refresh_token_expires_at = token_response.refresh_expires_in
            .and_then(|expires_in| super::expires_at_from_now(Some(expires_in)))
            .or(refresh_context.refresh_token_expires_at);

        let stored_token = super::StoredToken {
            resource: ldap_token.resource.clone(),
            id_token: ldap_token.id_token.clone(),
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
    ) -> (&'static str, &'static str) {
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

    pub(crate) fn GetLdapToken(session_token: &str) -> Option<(String, String)> {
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
