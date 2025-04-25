use crate::Interfaces::IDynamic::IDynamic;
use jsonwebtoken::{
    decode, decode_header,
    errors::ErrorKind,
    jwk::{AlgorithmParameters, JwkSet},
    DecodingKey, TokenData, Validation,
};
use serde_json::{json, Value};
use std::{any::Any, collections::HashMap};

#[derive(Default)]
pub struct UserAuthManager {}

/*
 * This implementation is used to implement the Send and Sync traits
 */
unsafe impl Send for UserAuthManager {}
unsafe impl Sync for UserAuthManager {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for UserAuthManager {
    /*
     * This function returns the plugin as any
     */
    fn as_any(&self) -> &dyn Any {
        self
    }

    /*
     * This function returns the plugin as mutable any
     */
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl UserAuthManager {
    pub fn decoder(
        jwt: &str,
        audienceId: &str,
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        let splitter: Vec<_> = jwt.split('=').collect();
        if splitter.len() > 1 {
            let TOKEN = splitter[1];
            let header = decode_header(TOKEN).unwrap();

            let Some(kid) = header.kid else {
                return Err(ErrorKind::InvalidKeyFormat);
            };

            let Some(x5) = header.x5t else {
                return Err(ErrorKind::InvalidKeyFormat);
            };

            let jwks: JwkSet = serde_json::from_value(json!({
                "keys": [{ "kty": "RSA", "alg": "RS256", "kid": kid, "e" : "AQAB", "n" : x5}]
            }))
            .unwrap();

            let Some(jwk) = jwks.find(&kid) else {
                return Err(ErrorKind::ExpiredSignature);
            };

            let decoding_key_result = match &jwk.algorithm {
                AlgorithmParameters::RSA(rsa) => DecodingKey::from_rsa_components(&rsa.n, &rsa.e),
                _ => unreachable!("algorithm should be a RSA"),
            };
            if let Ok(decoding_key) = decoding_key_result {
                let validation = {
                    let mut validation = Validation::new(header.alg);
                    validation.set_audience(&[audienceId]);
                    validation.validate_exp = false;
                    validation.insecure_disable_signature_validation();
                    validation
                };

                let jwtTokenResult =
                    decode::<HashMap<String, serde_json::Value>>(TOKEN, &decoding_key, &validation);
                if let Ok(jwtToken) = jwtTokenResult {
                    return Ok(jwtToken);
                } else {
                    return Err(ErrorKind::InvalidToken);
                }
            }
        }

        Err(ErrorKind::InvalidAlgorithmName)
    }
}
