use super::UserAuthorization::UserAuthorization::processPersistUser;
use jsonwebtoken::TokenData;
use rocket::http::{Cookie, CookieJar, SameSite};
use std::collections::HashMap;
use Common::{Interfaces::IAuthorize::IAuthorize, User::UserAuthManager::UserAuthManager};
use Entities::Data::UserCore::UserCore;

#[derive(Debug, Default)]
struct JwTokenManager {
    tokens: HashMap<String, String>,
}

impl IAuthorize for JwTokenManager {
    fn GetSid(&self, jwt: &TokenData<HashMap<String, serde_json::Value>>) -> String {
        let sessionId = jwt.claims["sid"].as_str().unwrap().to_string();
        sessionId
    }

    fn CreateUser(&self, jwt: &TokenData<HashMap<String, serde_json::Value>>) -> String {
        let user = UserCore {
            id: String::default(),
            user_name: jwt.claims["unique_name"].as_str().unwrap().to_string(),
            first_name: jwt.claims["given_name"].as_str().unwrap().to_string(),
            last_name: jwt.claims["family_name"].as_str().unwrap().to_string(),
        };

        serde_json::to_string(&user).unwrap()
    }
}

impl JwTokenManager {
    fn login(&mut self, token: &str, cookies: &CookieJar<'_>, audienceId: &str) -> Option<String> {
        let mut cookieValue = None;
        let jwtResult = UserAuthManager::decoder(token, audienceId);
        if let Ok(jwt) = jwtResult.as_ref() {
            let sid = self.GetSid(jwt);
            let userAsJson = self.CreateUser(jwt);

            let mainConfig = crate::MainConfigFactory::getConfig();
            let doamin = match mainConfig.domain {
                Some(doamin) => doamin,
                None => "localhost".to_string(),
            };

            let ref cookie = Cookie::build(("session_id", sid.to_string()))
                .same_site(SameSite::Lax)
                .domain(doamin)
                .secure(mainConfig.secureCookie)
                .http_only(mainConfig.httpOnlyCookie)
                .build();

            cookies.add(cookie.clone());

            let result = processPersistUser(&userAsJson);
            self.addToken(&sid, token);
            if result {
                cookieValue = Some(cookie.value().to_string());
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
        cookies.remove("session_id");
        let jwtResult = UserAuthManager::decoder(token, audienceId);
        if let Ok(jwt) = jwtResult.as_ref() {
            let sid = self.GetSid(jwt);
            let userAsJson = self.CreateUser(jwt);
            result = processPersistUser(&userAsJson);
            result = result && self.removeToken(&sid);
        }

        result
    }

    fn addToken(&mut self, sessionId: &str, token: &str) -> bool {
        let mut result = false;
        if !self.tokens.contains_key(sessionId) {
            self.tokens.insert(sessionId.to_string(), token.to_string());
            result = self.tokens.contains_key(sessionId);
        }

        result
    }

    fn removeToken(&mut self, sessionId: &str) -> bool {
        let mut result = false;
        if self.tokens.contains_key(sessionId) {
            result = self.tokens.remove(sessionId).is_some();
        }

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
    use rocket::http::CookieJar;
    use std::sync::{Mutex, OnceLock};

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

    pub(crate) fn GetToken(sessionId: &str) -> Option<String> {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.getToken(sessionId)
    }
}
