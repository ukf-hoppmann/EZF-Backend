/// `JwTokenManager` is responsible for managing JWT tokens, user sessions, and OpenID configuration/public keys.
///
/// # Fields
/// - `oiconfig`: Stores the OpenID configuration as a JSON value.
/// - `oipublickey`: Stores the OpenID public key as a string.
/// - `tokens`: Maps session IDs to JWT tokens.
///
/// # Implements
/// Implements the `IAuthorize` trait, providing methods for:
/// - Extracting session IDs from JWT claims.
/// - Creating user representations from JWT claims.
/// - Checking user group membership from JWT claims.
/// - Saving and reading OpenID configuration and public keys.
///
/// # Methods
/// - `readoiconfig`: Reads OpenID configuration from a remote endpoint.
/// - `saveOiConfig`: Saves the OpenID configuration.
/// - `saveOiPublicKey`: Extracts and saves the OpenID public key from the configuration.
/// - `login`: Handles user login, sets session cookies, and persists user data.
/// - `logout`: Handles user logout, removes session cookies, and cleans up tokens.
/// - `addToken`: Adds a JWT token to the session map.
/// - `removeToken`: Removes a JWT token from the session map.
/// - `getToken`: Retrieves a JWT token by session ID.
///
/// # Usage
/// Use the `JwTokenFactory` module to interact with the singleton instance of `JwTokenManager`:
/// - `Login`: Logs in a user and sets the session cookie.
/// - `Logout`: Logs out a user and removes the session cookie.
/// - `HasValidUserGroup`: Checks if a user belongs to a specific group.
/// - `GetToken`: Retrieves a JWT token for a session.
/// - `GetOiPublicKey`: Retrieves the current OpenID public key.
///
/// # Thread Safety
/// The singleton instance is protected by a `Mutex` to ensure thread safety across concurrent accesses.
///
/// # Dependencies
/// Relies on external modules for configuration, logging, HTTP requests, and user management.
use chrono::{Duration, Utc};
use jsonwebtoken::TokenData;
use rocket::{
    http::{Cookie, CookieJar, SameSite},
    time::OffsetDateTime,
};
use serde_json::Value;
use std::{collections::HashMap, path::PathBuf};
use uuid::Uuid;
use Common::{
    Helper::Functions::{getHomeDir, to_static_str},
    Interfaces::IAuthorize::IAuthorize,
    Net::SecureHttp::SecureHttpFactory,
    User::UserAuthManager::UserAuthManager,
};
use Entities::Data::{ConfigMapper::MappingKey, UserCore::UserCore};
use Infrastructure::MainSetup::{ConfigUsergroupFactory, MainConfigFactory};

static __SIMULATEUSER__: bool = false;

#[derive(Debug, Default)]
struct JwTokenManager {
    oiconfig: Value,
    oipublickey: String,
    tokens: HashMap<String, String>,
}

impl IAuthorize for JwTokenManager {
    fn GetSid(&self, jwt: &TokenData<HashMap<String, serde_json::Value>>, sidkey: &str) -> String {
        let sessionId = jwt.claims[sidkey].as_str().unwrap().to_string();
        sessionId
    }

    fn CreateUserObject(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str,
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
        userkeys: &str,
        usergroupkeys: &str,
    ) -> String {
        let mut group = String::default();
        let params: Vec<&str> = userkeys.split(';').collect();
        let userid = jwt.claims[params[0]].as_str().unwrap();
        let username = jwt.claims[params[1]].as_str().unwrap();

        let keys = usergroupkeys.split(';').collect::<Vec<&str>>();
        let claim = *keys.first().unwrap();
        if jwt.claims[claim].is_array() {
            let arr = jwt.claims[claim].as_array().unwrap();
            for i in 1..keys.len() {
                let found = arr.iter().enumerate().find(|s| {
                    s.1.as_str()
                        .unwrap()
                        .to_lowercase()
                        .eq(&keys[i].to_lowercase())
                });

                let result = found.is_some();
                if result {
                    let foundGroup = to_static_str(found.unwrap().1.as_str().unwrap().to_string());
                    match foundGroup {
                        "ROL-ACL-EZFINDINGS-EZFUser" => {
                            group = format!(",{}", "ROL-ACL-EZFINDINGS-EZF-MV_Onco");
                        }
                        _ => {
                            group = format!(",{}", foundGroup.to_string());
                        }
                    }
                    break;
                }
            }
        }

        if __SIMULATEUSER__ {
            // !!!here you can simulate to login with user belongs to another user group for test reasons!!!
            "AD\\boerries,T+R1ESh2dRrztG/ZECZTwaCX6RIzAEDuUz0+iukJQl8=,ROL-ACL-EZFINDINGS-EZF-MV-HumGen".to_string()
        } else {
            format!("{},{}{}", username, userid, group)
        }
    }

    fn HasUserGroup(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str,
    ) -> bool {
        let mut result = false;
        let keys = usergroupkeys.split(';').collect::<Vec<&str>>();
        let claim = *keys.first().unwrap();
        if jwt.claims[claim].is_array() {
            let arr = jwt.claims[claim].as_array().unwrap();
            for i in 1..keys.len() {
                let found = arr.iter().enumerate().find(|s| {
                    s.1.as_str()
                        .unwrap()
                        .to_lowercase()
                        .eq(&keys[i].to_lowercase())
                });

                result = found.is_some();
                if result {
                    break;
                }
            }
        }

        result
    }

    fn saveOiPublicKey(&mut self, keys: (&str, &str)) -> bool {
        let endpoint = self.oiconfig[keys.0].as_str().unwrap().to_string();
        let json = self.readoiconfig(&endpoint);
        let object = json.as_object().unwrap();
        let foundOuter = object.iter().enumerate().find(|s| {
            let arr = s.1 .1.as_array().unwrap().clone();
            let foundInner = arr.iter().enumerate().find(|t| {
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
    }
}

impl JwTokenManager {
    fn readoiconfig(&mut self, endpoint: &str) -> Value {
        let mut path = PathBuf::from(getHomeDir());
        path.push("deployment");

        let responseResult = async_std::task::block_on(async {
            let response = SecureHttpFactory::Get(
                path.as_os_str().to_str().unwrap(),
                endpoint,
                false,
                "",
                Common::Net::SecureHttp::JSONHEADER,
                "",
                "",
                false,
                true,
                None,
            )
            .await?;

            Some(response)
        });

        if let Some(response) = responseResult {
            if response.issuccessstatuscode {
                let res = serde_json::from_str::<Value>(&response.result);
                if let Ok(json) = res {
                    return json;
                }
            }
        }

        Value::Null
    }

    fn saveOiConfig(&mut self, endpoint: &str) -> bool {
        let result = self.readoiconfig(endpoint);
        self.oiconfig = result;
        !self.oiconfig.is_null()
    }

    fn CreateUserGroupConfiguration(
        &self,
        jwt: &TokenData<HashMap<String, Value>>,
        usergroupkeys: &str,
        userIdent: &str,
    ) -> bool {
        let mut result = false;
        let keys = usergroupkeys.split(';').collect::<Vec<&str>>();
        let claim = *keys.first().unwrap();
        if jwt.claims[claim].is_array() {
            let parts = userIdent.split(',').collect::<Vec<&str>>();
            let ref ident = format!("{},{}", parts[0], parts[1]);

            let arr = jwt.claims[claim].as_array().unwrap();
            let mut usergroups = ConfigUsergroupFactory::getConfigUserGroups();
            for i in 1..keys.len() {
                let found = arr.iter().enumerate().find(|s| {
                    s.1.as_str()
                        .unwrap()
                        .to_lowercase()
                        .eq(&keys[i].to_lowercase())
                });

                result = found.is_some();
                if result {
                    let group = to_static_str(found.unwrap().1.as_str().unwrap().to_string());
                    match group {
                        "ROL-ACL-EZFINDINGS-EZFUser" | "ROL-ACL-EZFINDINGS-EZF-MV_Onco" => {
                            usergroups.onco_users.insert(
                                MappingKey {
                                    key: ident.to_string(),
                                },
                                "ROL-ACL-EZFINDINGS-EZF-MV_Onco".to_string(),
                            );
                        }
                        "ROL-ACL-EZFINDINGS-EZF-MV-HumGen" => {
                            usergroups.humgen_users.insert(
                                MappingKey {
                                    key: ident.to_string(),
                                },
                                group.to_string(),
                            );
                        }
                        _ => todo!(),
                    }
                }
            }

            result = result && ConfigUsergroupFactory::rebuildUserGroups(&usergroups, true);
        }

        result
    }

    fn login(&mut self, token: &str, cookies: &CookieJar<'_>, audienceId: &str) -> Option<String> {
        let mut cookieValue = None;
        let mainConfig = MainConfigFactory::getConfig();

        if self.saveOiConfig(&mainConfig.oiconfiguration) {
            let keys = mainConfig.oisecretkeys.split_once(';').unwrap();
            if self.saveOiPublicKey(keys) {
                Common::Logging::Logger::Log::Dump(
                    "Public key: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Debug,
                    &[&format!("\x1b[34m{}\x1b[0m", self.oipublickey)],
                );
            }
        }

        let jwtResult = UserAuthManager::decoder(token, audienceId, &self.oipublickey);
        if let Ok(jwt) = jwtResult.as_ref() {
            let sid = self.GetSid(jwt, &mainConfig.oisidkey);
            let userAsJson = self.CreateUserObject(jwt, &mainConfig.oiuserkeys);
            let userident =
                self.CreateIdentifier(jwt, &mainConfig.oiuserkeys, &mainConfig.oiusergroupkeys);

            // Create a cookie with the session ID
            let doamin = match mainConfig.domain {
                Some(doamin) => doamin,
                None => "localhost".to_string(),
            };

            let expire = Utc::now() + Duration::seconds(mainConfig.cookieExpireSeconds);
            // Convert chrono::DateTime<Utc> to time::OffsetDateTime for cookie expiration
            let d_offset = OffsetDateTime::from_unix_timestamp(expire.timestamp()).ok();
            let ref cookie = Cookie::build(("session_id", sid.to_string()))
                .same_site(SameSite::Lax)
                .domain(doamin)
                .secure(mainConfig.secureCookie)
                .http_only(mainConfig.httpOnlyCookie)
                .expires(d_offset)
                .build();

            cookies.add(cookie.clone());

            Common::Logging::Logger::Log::Dump(
                "{}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Info,
                &[&format!("\x1b[34m{:?}\x1b[0m", cookie)],
            );

            // !!this is a temporary solution for a simple user management (GKO)
            let mut result =
                self.CreateUserGroupConfiguration(jwt, &mainConfig.oiusergroupkeys, &userident);

            let persistingResult =
                crate::ApiHelper::ApiCalls::processPersistUser(&userident, &userAsJson, false);

            result = result && persistingResult.is_ok();
            if !result {
                Common::Logging::Logger::Log::Dump(
                    "Authorization error: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&persistingResult.err().unwrap().to_string()],
                );
            }
            result = result && self.addToken(&sid, token);
            if result {
                cookieValue = Some(cookie.value().to_string());

                let params: Vec<&str> = mainConfig.oiuserkeys.split(';').collect();
                Common::Logging::Logger::Log::Dump(
                    "User login: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Info,
                    &[&format!(
                        "\x1b[31m{}\x1b[0m",
                        jwt.claims[params[1]].as_str().unwrap(),
                    )],
                );
            }
        } else {
            Common::Logging::Logger::Log::Dump(
                "JWT decode error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&format!("{:?}", jwtResult.err().unwrap())],
            );
        }

        cookieValue
    }

    fn logout(&mut self, token: &str, cookies: &CookieJar<'_>, audienceId: &str) -> bool {
        let mut result = false;
        let mainConfig = MainConfigFactory::getConfig();

        cookies.remove("session_id");
        let jwtResult = UserAuthManager::decoder(token, audienceId, &self.oipublickey);
        if let Ok(jwt) = jwtResult.as_ref() {
            let sid = self.GetSid(jwt, &mainConfig.oisidkey);
            result = self.removeToken(&sid);
            let params: Vec<&str> = mainConfig.oiuserkeys.split(';').collect();

            Common::Logging::Logger::Log::Dump(
                "User logout: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Info,
                &[&format!(
                    "\x1b[31m{}\x1b[0m",
                    jwt.claims[params[1]].as_str().unwrap(),
                )],
            );
        }

        result
    }

    fn addToken(&mut self, sessionId: &str, token: &str) -> bool {
        if !self.tokens.contains_key(sessionId) {
            self.tokens.insert(sessionId.to_string(), token.to_string());
        }

        let result = self.tokens.contains_key(sessionId);
        result
    }

    fn removeToken(&mut self, sessionId: &str) -> bool {
        if self.tokens.contains_key(sessionId) {
            self.tokens.remove(sessionId);
        }

        let result = !self.tokens.contains_key(sessionId);
        result
    }

    fn getToken(&self, sessionId: &str) -> Option<String> {
        if self.tokens.contains_key(sessionId) {
            return Some(self.tokens[sessionId].clone());
        }

        None
    }
}

pub(crate) mod JwTokenFactory {
    use jsonwebtoken::TokenData;
    use rocket::http::CookieJar;
    use serde_json::Value;
    use std::{
        collections::HashMap,
        sync::{Mutex, OnceLock},
    };
    use Common::Interfaces::IAuthorize::IAuthorize;

    struct SingletonReader {
        inner: Mutex<super::JwTokenManager>,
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
            inner: Mutex::new(super::JwTokenManager::default()),
        })
    }

    pub(crate) fn Login(token: &str, cookies: &CookieJar<'_>, audienceId: &str) -> Option<String> {
        let s = getInstance();
        let mut jwtManager = s.inner.lock().unwrap();
        jwtManager.login(token, cookies, audienceId)
    }

    pub(crate) fn Logout(token: &str, cookies: &CookieJar<'_>, audienceId: &str) -> bool {
        let s = getInstance();
        let mut jwtManager = s.inner.lock().unwrap();
        jwtManager.logout(token, cookies, audienceId)
    }

    pub(crate) fn HasValidUserGroup(
        jwt: &TokenData<HashMap<String, Value>>,
        usergroupkeys: &str,
    ) -> bool {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.HasUserGroup(jwt, usergroupkeys)
    }

    pub(crate) fn GetUserIdentifier(
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        userkeys: &str,
        usergroupkeys: &str,
    ) -> String {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.CreateIdentifier(jwt, userkeys, usergroupkeys)
    }

    pub(crate) fn GetToken(sessionId: &str) -> Option<String> {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.getToken(sessionId)
    }

    pub(crate) fn GetOiPublicKey() -> String {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.oipublickey.clone()
    }
}
