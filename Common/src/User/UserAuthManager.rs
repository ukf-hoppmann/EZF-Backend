/// `UserAuthManager` is responsible for decoding and validating JWT tokens within the authentication flow.
///
/// # Safety
///
/// This struct is marked as `Send` and `Sync` via unsafe implementations, allowing it to be safely shared and sent across threads.
///
/// # Trait Implementations
///
/// Implements the `IDynamic` trait, providing dynamic casting capabilities for plugin management.
///
/// # Methods
///
/// ## `decoder`
///
/// Decodes and validates a JWT token. It extracts the signature, parses the token header, and validates claims such as audience and key identifiers.
/// Supports RSA-based JWTs and integrates with JWK sets for key discovery.
///
/// - `jwt`: The JWT token as a string.
/// - `audienceId`: The expected audience claim.
/// - `publickey`: The public key in PEM format for signature verification.
///
/// Returns a `Result` containing the decoded token data as a `HashMap` or a `jsonwebtoken::errors::ErrorKind` on failure.
///
/// ## `validator`
///
/// Validates the JWT token using the provided audience, signature, and public key.
///
/// - `token`: The JWT token as a string.
/// - `audienceId`: The expected audience claim.
/// - `signature`: The extracted signature from the token.
/// - `publickey`: The public key in PEM format for signature verification.
///
/// Returns a `Result` containing the decoded token data as a `HashMap` or a `jsonwebtoken::errors::ErrorKind` on failure.
///
/// # Error Handling
///
/// Errors during decoding, validation, or key extraction are mapped to custom error kinds from the `jsonwebtoken` crate.
///
/// # Logging
///
/// Uses the application's logging system to output debug and error information during the validation process.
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

/// `UserAuthManager` provides functionality for decoding and validating JWT tokens
/// within the authentication flow. It extracts and verifies the JWT signature,
/// parses token headers, and validates claims such as audience and key identifiers.
/// The manager supports RSA-based JWTs and integrates with JWK sets for key discovery.
/// Errors during decoding, validation, or key extraction are mapped to custom error kinds.
impl UserAuthManager {
    pub fn decoder(
        jwt: &str,
        audienceId: &str,
        publickey: &str
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        let splitter = jwt.split_once('=');
        let mut signature = None;
        if splitter.is_some() {
            let TOKEN = splitter.unwrap().1;
            match decode_header(TOKEN) {
                Ok(_header) => {
                    // Die Signatur ist im dritten Teil des Tokens
                    let parts: Vec<&str> = jwt.split('.').collect();
                    if parts.len() == 3 {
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

            return UserAuthManager::validator(TOKEN, audienceId, signature.as_ref(), publickey);
        }

        Err(ErrorKind::InvalidToken)
    }

    fn validator(
        token: &str,
        audienceId: &str,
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
        validation.set_audience(&[audienceId]);
        validation.validate_exp = false;

        let pem = format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----", publickey);

        let token_data;
        let decodingkey = DecodingKey::from_rsa_pem(pem.as_bytes()).map_err(|e| e.into_kind())?;
        let _ = match
            decode::<HashMap<String, serde_json::Value>>(token, &decodingkey, &validation)
        {
            Ok(data) => {
                token_data = data;
                crate::Logging::Logger::Log::Dump(
                    "Token data result: {}",
                    crate::Logging::LogConstants::LOGGERDEF,
                    log::LevelFilter::Debug,
                    &[&format!("{:?}", token_data)]
                );
                token_data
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

        //        if decode::<HashMap<String, serde_json::Value>>(token, &decodingkey, &validation).is_ok() {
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

        //        if let Ok(decoding_key) = decoding_key_result {
        validation.insecure_disable_signature_validation();

        let parsedToken = match
            decode::<HashMap<String, serde_json::Value>>(token, &decoding_key, &validation)
        {
            Ok(data) => data,
            Err(e) => {
                crate::Logging::Logger::Log::Dump(
                    "Error validating JWT: {}",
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
