/// UserAuthManager is responsible for decoding and validating JWT tokens.
///
/// This struct provides functionality to decode JWT tokens and validate their signatures
/// using RSA public keys. It implements the IDynamic trait for dynamic type casting and
/// is marked as Send and Sync for thread-safe usage.
///
/// # Methods
///
/// ## decoder
/// Decodes a JWT token and extracts its signature.
///
/// # Arguments
/// * `jwt` - The JWT token string to decode
/// * `clientid` - The client ID for audience validation
/// * `publickey` - The RSA public key in PEM format for signature verification
///
/// # Returns
/// `Result<TokenData<HashMap<String, Value>>, ErrorKind>` - The decoded token data or an error
///
/// # Errors
/// Returns `ErrorKind::Base64` if the signature cannot be base64 decoded
/// Returns other `ErrorKind` variants if the token header cannot be decoded
///
/// ## validator (private)
/// Validates a JWT token using JWK (JSON Web Key) and signature verification.
///
/// # Arguments
/// * `token` - The JWT token to validate
/// * `clientid` - The client ID for audience validation
/// * `signature` - Optional hex-encoded signature string
/// * `publickey` - The RSA public key in PEM format
///
/// # Returns
/// `Result<TokenData<HashMap<String, Value>>, ErrorKind>` - The validated token data or an error
///
/// # Errors
/// Returns various `ErrorKind` variants for invalid headers, missing claims, encoding errors,
/// or signature validation failures
use crate::Interfaces::IDynamic::IDynamic;
use base64::{ engine::general_purpose::{ self }, Engine as _ };
use jsonwebtoken::{
    decode,
    decode_header,
    errors::ErrorKind,
    jwk::{ AlgorithmParameters, JwkSet },
    DecodingKey,
    TokenData,
    Validation,
};
use serde_json::{ json, Value };
use std::{ any::Any, collections::HashMap };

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
        clientid: &str,
        publickey: &str
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        let mut signature = None;
        match decode_header(jwt) {
            Ok(_header) => {
                // Die Signatur ist im dritten Teil des Tokens
                let parts: Vec<&str> = jwt.split('.').collect();
                if 3 == parts.len() {
                    let signature_b64 = parts[2];
                    // Base64 decode der Signatur
                    match general_purpose::URL_SAFE_NO_PAD.decode(signature_b64) {
                        Ok(signature_bytes) => {
                            // Optional: Signatur in hex anzeigen
                            let signature_hex_str: String = signature_bytes
                                .iter()
                                .map(|byte| format!("{:02x}", byte))
                                .collect();
                            signature = Some(signature_hex_str);
                        }
                        Err(e) => {
                            return Err(ErrorKind::Base64(e));
                        }
                    }
                }
            }
            Err(e) => {
                return Err(e.into_kind());
            }
        }

        return UserAuthManager::validator(jwt, clientid, signature.as_ref(), publickey);
    }

    fn validator(
        token: &str,
        clientid: &str,
        signature: Option<&String>,
        publickey: &str
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        crate::Logging::Logger::Log::Dump(
            "JWT signature: {}",
            crate::Logging::LogConstants::LOGGERDEF,
            log::LevelFilter::Debug,
            &[&format!("\x1b[34m{}\x1b[0m", signature.unwrap())]
        );

        let header = match decode_header(token) {
            Ok(hdr) => hdr,
            Err(e) => {
                return Err(e.into_kind());
            }
        };

        let Some(kid) = header.kid else {
            return Err(ErrorKind::InvalidKeyFormat);
        };

        let Some(x5t) = header.x5t else {
            return Err(ErrorKind::InvalidKeyFormat);
        };

        let jwks: JwkSet = match
            serde_json::from_value(
                json!({
            "keys": [{ "kty": "RSA", "alg": "RS256", "kid": kid, "e" : "AQAB", "n" : x5t}]
        })
            )
        {
            Ok(jwks) => jwks,
            Err(e) => {
                crate::Logging::Logger::Log::Dump(
                    "Error parsing JWK set: {}",
                    crate::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&format!("\x1b[31m{}\x1b[0m", e)]
                );
                return Err(ErrorKind::InvalidAlgorithm);
            }
        };

        let Some(jwk) = jwks.find(&kid) else {
            return Err(ErrorKind::ExpiredSignature);
        };

        let mut validation = Validation::new(header.alg);
        validation.set_audience(&[clientid]);
        validation.validate_exp = false;

        let pem = format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----", publickey);

        let decodingkey = DecodingKey::from_rsa_pem(pem.as_bytes()).map_err(|e| e.into_kind())?;
        let _ = match
            decode::<HashMap<String, serde_json::Value>>(token, &decodingkey, &validation)
        {
            Ok(data) => {
                crate::Logging::Logger::Log::Dump(
                    "Decoded token data result: {}",
                    crate::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Debug,
                    &[&format!("\x1b[35m{:?}\x1b[0m", data)]
                );
                data
            }
            Err(e) => {
                crate::Logging::Logger::Log::Dump(
                    "Error decoding JWT: {}",
                    crate::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&format!("\x1b[31m{}\x1b[0m", e)]
                );
                return Err(e.into_kind());
            }
        };

        let decoding_key_result = match &jwk.algorithm {
            AlgorithmParameters::RSA(rsa) => DecodingKey::from_rsa_components(&rsa.n, &rsa.e),
            _ => unreachable!("algorithm should be a RSA"),
        };

        let decoding_key = match decoding_key_result {
            Ok(key) => key,
            Err(e) => {
                crate::Logging::Logger::Log::Dump(
                    "Error creating decoding key: {}",
                    crate::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&format!("\x1b[31m{}\x1b[0m", e)]
                );
                return Err(e.into_kind());
            }
        };

        validation.insecure_disable_signature_validation();

        let parsedToken = match
            decode::<HashMap<String, serde_json::Value>>(token, &decoding_key, &validation)
        {
            Ok(data) => data,
            Err(e) => {
                crate::Logging::Logger::Log::Dump(
                    "Error validating decoding key: {}",
                    crate::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Error,
                    &[&format!("\x1b[31m{}\x1b[0m", e)]
                );
                return Err(e.into_kind());
            }
        };

        Ok(parsedToken)
    }
}
