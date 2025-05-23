use jsonwebtoken::TokenData;
use serde_json::Value;
use std::collections::HashMap;

pub trait IAuthorize {
    fn GetSid(&self, jwt: &TokenData<HashMap<String, Value>>, sidkey: &str) -> String;
    fn CreateUser(&self, jwt: &TokenData<HashMap<String, Value>>, userkeys: &str) -> String;
    fn saveOiPublicKey(&mut self, keys: (&str, &str)) -> bool;
    fn HasUserGroup(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str,
    ) -> bool;
}
