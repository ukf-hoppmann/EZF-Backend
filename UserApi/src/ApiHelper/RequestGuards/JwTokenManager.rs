use std::collections::HashMap;

#[derive(Debug, Default)]
struct JwTokenManager {
    tokens: HashMap<String, String>,
}

impl JwTokenManager {
    fn addToken(&mut self, sessionId: &str, token: &str) -> bool {
        if !self.tokens.contains_key(sessionId) {
            return self
                .tokens
                .insert(sessionId.to_string(), token.to_string())
                .is_some();
        }

        false
    }

    fn removeToken(&mut self, sessionId: &str) -> bool {
        if self.tokens.contains_key(sessionId) {
            return self.tokens.remove(sessionId).is_some();
        }

        false
    }

    fn getToken(&self, sessionId: &str) -> Option<String> {
        if self.tokens.contains_key(sessionId) {
            return Some(self.tokens[sessionId].clone());
        }

        None
    }
}

pub(crate) mod JwTokenFactory {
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

    pub(crate) fn AddToken(sessionId: &str, token: &str) -> bool {
        let s = getInstance();
        let mut jwtManager = s.inner.lock().unwrap();
        jwtManager.addToken(sessionId, token)
    }

    pub(crate) fn RemoveToken(sessionId: &str) -> bool {
        let s = getInstance();
        let mut jwtManager = s.inner.lock().unwrap();
        jwtManager.removeToken(sessionId)
    }

    pub(crate) fn GetToken(sessionId: &str) -> Option<String> {
        let s = getInstance();
        let jwtManager = s.inner.lock().unwrap();
        jwtManager.getToken(sessionId)
    }
}
