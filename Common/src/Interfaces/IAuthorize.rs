use jsonwebtoken::TokenData;
use serde_json::Value;
use std::collections::HashMap;

pub trait IAuthorize {
    fn GetSid(&self, jwt: &TokenData<HashMap<String, Value>>) -> String;
    fn CreateUser(&self, jwt: &TokenData<HashMap<String, Value>>) -> String;
    fn saveOiPublicKey(&mut self, keys: (&str, &str)) -> bool;
}
