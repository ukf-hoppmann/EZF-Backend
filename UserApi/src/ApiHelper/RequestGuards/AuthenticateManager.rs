/// # JwTokenManager
///
/// A comprehensive JWT token management system that handles authentication, authorization,
/// and token lifecycle for OpenID Connect (OIDC) integration with Keycloak.
///
/// ## Overview
///
/// This module provides JWT token validation, user authentication, and session management
/// for API endpoints using OpenID Connect standards. It implements the `IAuthorize` trait
/// to extract and validate user claims from JWT tokens.
///
/// ## Main Components
///
/// ### LdapToken
/// Represents an LDAP/Keycloak token response containing access tokens, refresh tokens,
/// and token metadata. Deserializes from snake_case JSON format.
///
/// ### JwTokenManager
/// Core struct managing:
/// - OpenID configuration caching
/// - Public key storage for token verification
/// - Session token storage using HashMap
///
/// ## Key Features
///
/// - **JWT Validation**: Decodes and validates JWTs using public keys from OpenID endpoints
/// - **User Object Creation**: Extracts user identity information from token claims
/// - **User Group Validation**: Verifies user belongs to authorized groups
/// - **Session Management**: Maintains token-to-sessionId mapping
/// - **Cookie Management**: Creates secure HTTP-only cookies with configurable expiration
/// - **OIDC Integration**: Fetches OpenID configuration and public keys dynamically
///
/// ## Public API (JwTokenFactory)
///
/// Exposes singleton factory methods for:
/// - `Authenticate`: Validates LDAP token and creates authenticated session cookie
/// - `Logout`: Removes user session and clears cookies
/// - `HasValidUserGroup`: Checks if user belongs to authorized groups
/// - `GetToken`: Retrieves cached token by session ID
/// - `GetOiPublicKey`: Returns cached OIDC public key
///
/// ## Security Considerations
///
/// - Tokens stored in-memory with session ID mapping
/// - Public key fetched and cached from OpenID endpoint
/// - Cookies configured with HttpOnly, Secure, and SameSite attributes
/// - User group validation enforces authorization
///
/// ## Configuration Dependencies
///
/// Requires `MainConfig` providing:
/// - OIDC endpoint URLs
/// - Secret key identifiers
/// - User claim key mappings
/// - User group validation keys
/// - Cookie security settings
use chrono::{ Duration, Utc };
use jsonwebtoken::TokenData;
use rocket::{ http::{ Cookie, CookieJar, SameSite }, time::OffsetDateTime };
use serde::Deserialize;
use serde_json::Value;
use std::{ collections::HashMap, path::PathBuf };
use uuid::Uuid;
use Common::{
    Helper::Functions::to_static_str,
    Interfaces::IAuthorize::IAuthorize,
    User::{ KC_TOKEN, UserAuthManager::UserAuthManager },
};
use Entities::Data::UserCore::UserCore;
use Infrastructure::MainSetup::MainConfigFactory;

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
    tokens: HashMap<String, (String, String)>,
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
        let mut result = false;
        let keys = usergroupkeys.split(';').collect::<Vec<&str>>();
        let claim = *keys.first().unwrap();
        if jwt.claims[claim].is_array() {
            let arr = jwt.claims[claim].as_array().unwrap();
            for i in 1..keys.len() {
                let found = arr
                    .iter()
                    .enumerate()
                    .find(|s| { s.1.as_str().unwrap().to_lowercase().eq(&keys[i].to_lowercase()) });

                result = found.is_some();
                if result {
                    break;
                }
            }
        }

        result
    }

    fn saveOiPublicKey(
        &mut self,
        path: &PathBuf,
        header: &str,
        token: &str,
        keys: (&str, &str)
    ) -> bool {
        let endpoint = self.oiconfig[keys.0].as_str().unwrap().to_string();
        let valueOption = super::sync_get_oi_endpoint::<Value>(path, header, token, &endpoint);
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

    fn saveOiConfig(&mut self, path: &PathBuf, header: &str, token: &str, endpoint: &str) -> bool {
        let result = super::sync_get_oi_endpoint::<Value>(path, header, token, endpoint);
        if let Some(oiconfig) = result.as_ref() {
            self.oiconfig = oiconfig.clone();
        }
        !self.oiconfig.is_null()
    }

    fn authenticate(
        &mut self,
        path: &PathBuf,
        kc_token: &str,
        firstname: &mut String,
        lastname: &mut String
    ) -> Option<Cookie<'static>> {
        let mut cookie_value = None;
        let mainConfig = MainConfigFactory::getConfig();

        if
            self.saveOiConfig(
                path,
                Common::Net::SecureHttp::JSON_HEADER,
                "",
                super::AuthHelper::AuthHelper::configurl().as_str()
            )
        {
            let keys = mainConfig.oisecretkeys.split_once(';').unwrap();
            if self.saveOiPublicKey(path, Common::Net::SecureHttp::JSON_HEADER, "", keys) {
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
            kc_token,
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
                let userAsJson = self.CreateUserObject(token_data, &mainConfig.oiuserkeys);
                let userident = self.CreateIdentifier(token_data, &mainConfig.oiuserkeys);

                let firstlastName = self.CreateUserFirstLastName(
                    &token_data,
                    &mainConfig.oiuserkeys
                );

                *firstname = firstlastName.0.to_string();
                *lastname = firstlastName.1.to_string();

                // let cookie = rocket::http::Cookie
                //     ::build(rocket::http::Cookie::new("kc_token", kc_token.to_string()))
                //     .http_only(true)
                //     .build();

                let expire = Utc::now() + Duration::seconds(mainConfig.cookieExpireSeconds);
                let d_offset = OffsetDateTime::from_unix_timestamp(expire.timestamp()).ok();
                let cookie = rocket::http::Cookie
                    ::build(rocket::http::Cookie::new(KC_TOKEN, kc_token.to_string()))
                    .same_site(SameSite::Lax)
                    .domain(mainConfig.domain.unwrap_or("localhost".to_string()))
                    .secure(mainConfig.secureCookie)
                    .http_only(mainConfig.httpOnlyCookie)
                    .expires(d_offset)
                    .build();

                cookie_value = Some(cookie);

                // TODO GKO Hier solltest du die User-Informationen in einer Datenbank oder einem Cache speichern, um sie später für die Autorisierung zu verwenden.
                let mut result = self.HasValidUserGroup(token_data, &mainConfig.oiusergroupkeys);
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
                    result = result && self.addToken(&kc_token, (&ldap_token.resource, ld_token));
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

        let cookie = cookies.get(KC_TOKEN);
        if let Some(cookie) = cookie {
            let kc_token = cookie.value();
            result = self.removeToken(&kc_token);
            cookies.remove(KC_TOKEN);
        }

        result
    }

    fn addToken(&mut self, kc_token: &str, token: (&str, &str)) -> bool {
        if !self.tokens.contains_key(kc_token) {
            self.tokens.insert(kc_token.to_string(), (token.0.to_string(), token.1.to_string()));
        }

        let result = self.tokens.contains_key(kc_token);
        result
    }

    fn removeToken(&mut self, kc_token: &str) -> bool {
        if self.tokens.contains_key(kc_token) {
            self.tokens.remove(kc_token);
        }

        let result = !self.tokens.contains_key(kc_token);
        result
    }

    fn getToken(&self, kc_token: &str) -> Option<(String, String)> {
        if self.tokens.contains_key(kc_token) {
            return Some(self.tokens[kc_token].clone());
        }

        None
    }
}

pub(crate) mod AuthenticateTokenFactory {
    use jsonwebtoken::TokenData;
    use rocket::http::{ Cookie, CookieJar };
    use std::{ collections::HashMap, path::PathBuf, sync::{ Mutex, OnceLock } };
    use Common::Interfaces::IAuthorize::IAuthorize;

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
        firstname: &mut String,
        lastname: &mut String
    ) -> Option<Cookie<'static>> {
        let s = getInstance();
        let mut jwtManager = s.inner.lock().unwrap();
        jwtManager.authenticate(path, token, firstname, lastname)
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

    pub(crate) fn GetToken(kc_token: &str) -> Option<(String, String)> {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.getToken(kc_token)
    }

    pub(crate) fn GetOiPublicKey() -> String {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.oipublickey.clone()
    }
}
