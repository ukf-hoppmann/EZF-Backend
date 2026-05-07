/// `JwTokenManager` is responsible for managing JWT tokens, user authentication, and session cookies.
/// It implements the `IAuthorize` trait, providing methods for extracting session IDs, creating user objects,
/// generating user identifiers, validating user groups, and managing OpenID public keys. It also supports
/// simulation of user and user group for testing purposes.
///
/// # Fields
/// - `oiconfig`: Stores the OpenID configuration as a JSON value.
/// - `oipublickey`: The OpenID public key as a string.
/// - `tokens`: A map of session IDs to JWT tokens.
/// - `simulateduser`: Optionally stores a simulated user identifier for testing.
/// - `simulatedusergroup`: Optionally stores a simulated user group for testing.
///
/// # Key Methods
/// - `GetSid`: Extracts the session ID from a JWT.
/// - `CreateUserObject`: Constructs a user object from JWT claims.
/// - `CreateIdentifier`: Generates a unique identifier for the user, optionally including user group information.
/// - `HasValidUserGroup`: Checks if the JWT contains a valid user group.
/// - `saveOiPublicKey`: Retrieves and stores the OpenID public key.
/// - `CreateUserFirstLastName`: Extracts the user's first and last name from JWT claims.
/// - `isSimulatedUserGroup`: Checks if user group simulation is enabled.
/// - `readoiconfig`: Reads OpenID configuration from a remote endpoint.
/// - `saveOiConfig`: Loads and stores OpenID configuration.
/// - `login`: Handles user login, session cookie creation, and user group validation.
/// - `logout`: Handles user logout and session cleanup.
/// - `addToken`, `removeToken`, `getToken`: Manage the session token map.
///
/// # Usage
/// Use the `JwTokenFactory` module to interact with the singleton instance of `JwTokenManager` for login,
/// logout, and user/session management operations.

/// `JwTokenFactory` provides a singleton interface to the `JwTokenManager`.
/// It exposes functions for logging in and out users, validating user groups,
/// extracting user information, and retrieving tokens and public keys.
///
/// # Key Functions
/// - `Login`: Authenticates a user, creates a session, and sets a cookie.
/// - `Logout`: Logs out a user and removes their session.
/// - `HasValidUserGroup`: Checks if a JWT contains a valid user group.
/// - `CreateUserFirstLastName`: Extracts the user's first and last name from JWT claims.
/// - `GetUserIdentifier`: Generates a unique identifier for the user.
/// - `GetToken`: Retrieves the JWT token for a given session ID.
/// - `GetOiPublicKey`: Returns the current OpenID public key.
///
/// # Thread Safety
/// All operations are synchronized using a `Mutex` to ensure thread safety for the singleton instance.
use crate::ApiHelper::RequestGuards::UserGroupAuthentication::UserGroupAuthentication::CreateUserGroupConfiguration;
use chrono::{ Duration, Utc };
use jsonwebtoken::TokenData;
use rocket::{ http::{ Cookie, CookieJar, SameSite }, time::OffsetDateTime };
use serde_json::Value;
use std::{ collections::HashMap, path::PathBuf };
use uuid::Uuid;
use Common::{
    Helper::Functions::{ getHomeDir, to_static_str },
    Interfaces::IAuthorize::IAuthorize,
    Net::SecureHttp::SecureHttpFactory,
    User::UserAuthManager::UserAuthManager,
};
use Entities::Data::{ UserCore::UserCore, UserGroupsConfigCore::{ ROLE_EZF, ROLE_ONCO } };
use Infrastructure::MainSetup::MainConfigFactory;

#[derive(Debug, Default)]
struct JwTokenManager {
    oiconfig: Value,
    oipublickey: String,
    tokens: HashMap<String, String>,

    // !!for simulation only (GKO)!!
    simulateduser: Option<String>,
    simulatedusergroup: Option<String>,
}

impl IAuthorize for JwTokenManager {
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
        usergroupSupport: bool,
        userkeys: &str,
        usergroupkeys: &str
    ) -> String {
        let mut group = String::default();
        let params: Vec<&str> = userkeys.split(';').collect();
        let userid = jwt.claims[params[0]].as_str().unwrap();
        let username = jwt.claims[params[1]].as_str().unwrap();

        if usergroupSupport {
            let keys = usergroupkeys.split(';').collect::<Vec<&str>>();
            let claim = *keys.first().unwrap();
            if jwt.claims[claim].is_array() {
                let arr = jwt.claims[claim].as_array().unwrap();
                for i in 1..keys.len() {
                    let found = arr
                        .iter()
                        .enumerate()
                        .find(|s| {
                            s.1.as_str().unwrap().to_lowercase().eq(&keys[i].to_lowercase())
                        });

                    if found.is_some() {
                        let mut foundGroup = to_static_str(
                            found.unwrap().1.as_str().unwrap().to_string()
                        );
                        if self.isSimulatedUserGroup() {
                            foundGroup = to_static_str(
                                self.simulatedusergroup.as_ref().unwrap().clone()
                            );
                        }
                        match foundGroup {
                            ROLE_EZF => {
                                group = format!(",{}", ROLE_ONCO);
                            }
                            _ => {
                                group = format!(",{}", foundGroup.to_string());
                            }
                        }
                        break;
                    }
                }
            }
        }

        if usergroupSupport && self.isSimulatedUserGroup() {
            // !!!here you can simulate to login with user belongs to another user group for test reasons!!!
            format!("{}{}", self.simulateduser.as_ref().unwrap(), group)
        } else {
            format!("{},{}{}", username, userid, group)
        }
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

    fn saveOiPublicKey(&mut self, keys: (&str, &str)) -> bool {
        let endpoint = self.oiconfig[keys.0].as_str().unwrap().to_string();
        let json = self.readoiconfig(&endpoint);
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
    }
}

impl JwTokenManager {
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

    fn isSimulatedUserGroup(&self) -> bool {
        self.simulatedusergroup.is_some() && self.simulateduser.is_some()
    }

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
                None
            ).await?;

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

    fn login(&mut self, token: &str, cookies: &CookieJar<'_>, audienceId: &str) -> Option<String> {
        let mut cookieValue = None;
        let mainConfig = MainConfigFactory::getConfig();

        if let Some(usergroupsimulation) = mainConfig.usergroupsimulation.as_ref() {
            let usergroupParts = usergroupsimulation.split(',').collect::<Vec<&str>>();
            self.simulateduser = Some(format!("{},{}", usergroupParts[0], usergroupParts[1]));
            self.simulatedusergroup = Some(usergroupParts.last().unwrap().to_string());
        }

        if self.saveOiConfig(&mainConfig.oiconfiguration) {
            let keys = mainConfig.oisecretkeys.split_once(';').unwrap();
            if self.saveOiPublicKey(keys) {
                Common::Logging::Logger::Log::Dump(
                    "Public key: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Debug,
                    &[&format!("\x1b[34m{}\x1b[0m", self.oipublickey)]
                );
            }
        }

        let jwtResult = UserAuthManager::decoder(token, audienceId, &self.oipublickey);
        if let Ok(jwt) = jwtResult.as_ref() {
            let sid = self.GetSid(jwt, &mainConfig.oisidkey);
            let userAsJson = self.CreateUserObject(jwt, &mainConfig.oiuserkeys);
            let userident = self.CreateIdentifier(
                jwt,
                mainConfig.usergroupsupport,
                &mainConfig.oiuserkeys,
                &mainConfig.oiusergroupkeys
            );

            // Create a cookie with the session ID
            let doamin = match mainConfig.domain {
                Some(doamin) => doamin,
                None => "localhost".to_string(),
            };

            let firstlastName = self.CreateUserFirstLastName(&jwt, &mainConfig.oiuserkeys);
            let cookieSessionValue = format!(
                "{};{};{}",
                sid.to_string(),
                firstlastName.0,
                firstlastName.1
            );

            let expire = Utc::now() + Duration::seconds(mainConfig.cookieExpireSeconds);
            // Convert chrono::DateTime<Utc> to time::OffsetDateTime for cookie expiration
            let d_offset = OffsetDateTime::from_unix_timestamp(expire.timestamp()).ok();
            let ref cookie = Cookie::build((
                Common::User::SESSIONID.to_lowercase(),
                cookieSessionValue,
            ))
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
                &[&format!("\x1b[34m{:?}\x1b[0m", cookie)]
            );

            // !!this is a temporary solution for a simple user management (GKO)
            let mut result = self.HasValidUserGroup(jwt, &mainConfig.oiusergroupkeys);
            if result && mainConfig.usergroupsupport {
                result = CreateUserGroupConfiguration(
                    jwt,
                    &mainConfig.oiusergroupkeys,
                    &userident,
                    self.simulatedusergroup.as_ref()
                );
            } else if !result {
                cookies.remove(cookie.clone());
                cookieValue = None;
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
                result = result && self.addToken(&sid, token);
                if result {
                    cookieValue = Some(cookie.value().to_string());

                    let params: Vec<&str> = mainConfig.oiuserkeys.split(';').collect();
                    Common::Logging::Logger::Log::Dump(
                        "User login: {}",
                        Common::Logging::LogConstants::LOGGERDEF,
                        log::LevelFilter::Info,
                        &[&format!("\x1b[31m{}\x1b[0m", jwt.claims[params[1]].as_str().unwrap())]
                    );
                }
            } else {
                Common::Logging::Logger::Log::Dump(
                    "Authorization error: {}",
                    Common::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&"No valid user group found".to_string()]
                );

                self.logout(token, cookies, audienceId);
            }
        } else {
            Common::Logging::Logger::Log::Dump(
                "JWT decode error: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&format!("{:?}", jwtResult.err().unwrap())]
            );
        }

        cookieValue
    }

    fn logout(&mut self, token: &str, cookies: &CookieJar<'_>, audienceId: &str) -> bool {
        let mut result = false;
        let mainConfig = MainConfigFactory::getConfig();

        cookies.remove(Common::User::SESSIONID.to_lowercase());
        let jwtResult = UserAuthManager::decoder(token, audienceId, &self.oipublickey);
        if let Ok(jwt) = jwtResult.as_ref() {
            let sid = self.GetSid(jwt, &mainConfig.oisidkey);
            result = self.removeToken(&sid);
            let params: Vec<&str> = mainConfig.oiuserkeys.split(';').collect();

            Common::Logging::Logger::Log::Dump(
                "User logout: {}",
                Common::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Info,
                &[&format!("\x1b[31m{}\x1b[0m", jwt.claims[params[1]].as_str().unwrap())]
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
    use std::{ collections::HashMap, sync::{ Mutex, OnceLock } };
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
        usergroupkeys: &str
    ) -> bool {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.HasValidUserGroup(jwt, usergroupkeys)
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
        usergroupSupport: bool,
        userkeys: &str,
        usergroupkeys: &str
    ) -> String {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.CreateIdentifier(jwt, usergroupSupport, userkeys, usergroupkeys)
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
