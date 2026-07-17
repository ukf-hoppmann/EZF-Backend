/// Represents the data contained within a validated JSON Web Token (JWT).
///
/// This struct is typically returned after successfully decoding and verifying a JWT using the
/// `jsonwebtoken` crate. It contains both the claims extracted from the token and additional
/// metadata about the token itself, such as its header.
///
/// # Type Parameters
/// - `C`: The type of the claims contained in the token. This is usually a struct that implements
///   `serde::Deserialize`.
///
/// # Example
/// ```rust
/// use jsonwebtoken::{decode, DecodingKey, Validation, TokenData};
///
/// #[derive(Debug, serde::Deserialize)]
/// struct Claims {
///     sub: String,
///     exp: usize,
/// }
///
/// let token = "your.jwt.token";
/// let decoding_key = DecodingKey::from_secret("secret".as_ref());
/// let validation = Validation::default();
/// let token_data: TokenData<Claims> = decode::<Claims>(token, &decoding_key, &validation).unwrap();
/// println!("{:?}", token_data.claims);
/// ```
use jsonwebtoken::TokenData;
use serde_json::Value;
use std::{ collections::HashMap, path::PathBuf };

pub trait IAuthorize {
    fn GetSid(&self, jwt: &TokenData<HashMap<String, Value>>, sidkey: &str) -> String;
    fn CreateUserObject(&self, jwt: &TokenData<HashMap<String, Value>>, userkeys: &str) -> String;
    fn CreateIdentifier(&self, jwt: &TokenData<HashMap<String, Value>>, userkeys: &str) -> String;
    fn saveOiPublicKey(
        &mut self,
        path: &PathBuf,
        header: &str,
        keys: (&str, &str)
    ) -> impl std::future::Future<Output = bool> + Send;
    fn HasValidUserGroup(
        &self,
        jwt: &TokenData<HashMap<String, serde_json::Value>>,
        usergroupkeys: &str
    ) -> bool;
}
