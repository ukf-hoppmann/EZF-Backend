/// UserAuthManager is responsible for decoding and validating JWT tokens.
///
/// Security notes:
/// - The token algorithm is pinned to RS256 and is not taken from the token header.
/// - The token signature is validated using the configured RSA public key.
/// - `exp` and `nbf` are validated.
/// - Audience validation is enabled when a client id is provided.
/// - Issuer validation is available through `decoder_with_issuer`.
use crate::Interfaces::IDynamic::IDynamic;
use jsonwebtoken::{
    decode,
    decode_header,
    errors::ErrorKind,
    Algorithm,
    DecodingKey,
    TokenData,
    Validation,
};
use serde_json::Value;
use std::{any::Any, collections::HashMap};

#[derive(Default)]
pub struct UserAuthManager {}

/*
 * This implementation is used to implement the IDynamic trait
 */
impl IDynamic for UserAuthManager {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl UserAuthManager {
    /// Backwards-compatible JWT decoder.
    ///
    /// Prefer `decoder_with_issuer` when the expected issuer is known.
    pub fn decoder(
        jwt: &str,
        clientid: &str,
        publickey: &str,
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        Self::decoder_internal(jwt, clientid, publickey, None)
    }

    /// JWT decoder with issuer validation.
    pub fn decoder_with_issuer(
        jwt: &str,
        clientid: &str,
        publickey: &str,
        issuer: &str,
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        Self::decoder_internal(jwt, clientid, publickey, Some(issuer))
    }

    fn decoder_internal(
        jwt: &str,
        clientid: &str,
        publickey: &str,
        issuer: Option<&str>,
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        let header = decode_header(jwt).map_err(|e| e.into_kind())?;

        if header.alg != Algorithm::RS256 {
            return Err(ErrorKind::InvalidAlgorithm);
        }

        if header.kid.is_none() {
            return Err(ErrorKind::InvalidKeyFormat);
        }

        let mut validation = Validation::new(Algorithm::RS256);
        validation.validate_exp = true;
        validation.validate_nbf = true;

        if !clientid.trim().is_empty() {
            validation.set_audience(&[clientid]);
        }

        if let Some(issuer) = issuer.filter(|value| !value.trim().is_empty()) {
            validation.set_issuer(&[issuer]);
        }

        let pem = normalize_rsa_public_key(publickey);
        let decoding_key = DecodingKey::from_rsa_pem(pem.as_bytes())
            .map_err(|e| e.into_kind())?;

        decode::<HashMap<String, Value>>(jwt, &decoding_key, &validation).map_err(|e| {
            crate::Logging::Logger::Log::Dump(
                "Error validating JWT: {}",
                crate::Logging::LogConstants::LOGGERDEF,
                log::LevelFilter::Error,
                &[&format!("\x1b[31m{}\x1b[0m", e)],
            );
            e.into_kind()
        })
    }
}

fn normalize_rsa_public_key(publickey: &str) -> String {
    let trimmed = publickey.trim();

    if trimmed.contains("-----BEGIN PUBLIC KEY-----") {
        return trimmed.to_string();
    }

    format!(
        "-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----",
        trimmed,
    )
}
