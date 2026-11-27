//! OIDC discovery and JWT signature verification.
//!
//! The verifier loads the provider metadata and JWKS once, converts every
//! usable RSA signing JWK into a reusable [`DecodingKey`], and stores the key
//! by its `kid`. Verification therefore uses an actual cached public key and
//! does not rely on an unimplemented helper method.
use crate::ApiHelper::Http::JSON_HEADER;
use ApplicationConfig::MainConfig;
use jsonwebtoken::{
    decode,
    decode_header,
    errors::ErrorKind,
    Algorithm,
    DecodingKey,
    TokenData,
    Validation,
};
use serde::Deserialize;
use serde_json::Value;
use std::{ collections::HashMap, fmt, path::PathBuf };

#[derive(Clone, Default)]
pub(crate) struct OidcVerifier {
    issuer: String,
    signing_keys: HashMap<String, RsaSigningKey>,
}

/// A prepared RSA public key used to verify RS256 signatures.
///
/// `DecodingKey` deliberately does not implement `Debug`; the custom
/// `Debug` implementation of `OidcVerifier` therefore exposes only key IDs,
/// never key material.
#[derive(Clone)]
struct RsaSigningKey {
    public_key: DecodingKey,
}

impl fmt::Debug for OidcVerifier {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut key_ids = self.signing_keys.keys().map(String::as_str).collect::<Vec<_>>();
        key_ids.sort_unstable();

        formatter
            .debug_struct("OidcVerifier")
            .field("issuer", &self.issuer)
            .field("key_ids", &key_ids)
            .finish()
    }
}

#[derive(Debug, Deserialize)]
struct DiscoveryDocument {
    issuer: String,
    jwks_uri: String,
}

#[derive(Debug, Deserialize)]
struct JwksDocument {
    keys: Vec<JwkDocument>,
}

#[derive(Debug, Deserialize)]
struct JwkDocument {
    kid: String,
    kty: String,
    #[serde(default)]
    alg: Option<String>,
    #[serde(default, rename = "use")]
    key_use: Option<String>,
    n: String,
    e: String,
}

impl OidcVerifier {
    pub(crate) async fn from_discovery(
        config: &MainConfig,
        path: &PathBuf,
        discovery_url: &str,
        request_id: uuid::Uuid
    ) -> Result<Self, String> {
        let discovery = super
            ::get_oi_endpoint::<DiscoveryDocument>(
                config,
                path,
                JSON_HEADER,
                "",
                discovery_url,
                "OIDC_DISCOVERY",
                request_id
            ).await
            .or_else(|err|
                Err(
                    format!(
                        "Unable to load OIDC discovery document from {discovery_url} - Error: {err}"
                    )
                )
            )?;

        let issuer = discovery.issuer.trim().to_string();
        let jwks_uri = discovery.jwks_uri.trim().to_string();
        if issuer.is_empty() || jwks_uri.is_empty() {
            return Err("OIDC discovery document is missing issuer or jwks_uri".to_string());
        }

        let jwks = super
            ::get_oi_endpoint::<JwksDocument>(
                config,
                path,
                JSON_HEADER,
                "",
                &jwks_uri,
                "OIDC_JWKS",
                request_id
            ).await
            .or_else(|err|
                Err(format!("Unable to load OIDC JWKS from {jwks_uri} - Error: {err}"))
            )?;

        let mut signing_keys = HashMap::new();

        for key in jwks.keys {
            if !key.kty.eq_ignore_ascii_case("RSA") {
                continue;
            }
            if key.alg.as_deref().is_some_and(|algorithm| !algorithm.eq_ignore_ascii_case("RS256")) {
                continue;
            }
            if key.key_use.as_deref().is_some_and(|usage| !usage.eq_ignore_ascii_case("sig")) {
                continue;
            }

            let kid = key.kid.trim().to_string();
            let modulus = key.n.trim();
            let exponent = key.e.trim();
            if kid.is_empty() || modulus.is_empty() || exponent.is_empty() {
                continue;
            }

            let public_key = DecodingKey::from_rsa_components(modulus, exponent).map_err(|error|
                format!("OIDC JWKS key '{kid}' is not a valid RSA public key: {error}")
            )?;

            if signing_keys.insert(kid.clone(), RsaSigningKey { public_key }).is_some() {
                return Err(format!("OIDC JWKS contains duplicate key id '{kid}'"));
            }
        }

        if signing_keys.is_empty() {
            return Err("OIDC JWKS does not contain a usable RS256 signing key".to_string());
        }

        Ok(Self {
            issuer,
            signing_keys,
        })
    }

    #[cfg(test)]
    pub(crate) fn from_test_key(
        issuer: impl Into<String>,
        key_id: impl Into<String>,
        public_key: DecodingKey
    ) -> Self {
        Self {
            issuer: issuer.into(),
            signing_keys: HashMap::from([(key_id.into(), RsaSigningKey { public_key })]),
        }
    }

    pub(crate) fn verify(
        &self,
        token: &str,
        audience: &str
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        if self.issuer.is_empty() || self.signing_keys.is_empty() {
            return Err(ErrorKind::InvalidKeyFormat);
        }

        let audience = audience.trim();
        if audience.is_empty() {
            return Err(ErrorKind::InvalidAudience);
        }

        let header = decode_header(token).map_err(|error| error.into_kind())?;
        if header.alg != Algorithm::RS256 {
            return Err(ErrorKind::InvalidAlgorithm);
        }

        let key_id = header.kid
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(ErrorKind::InvalidKeyFormat)?;
        let signing_key = self.signing_keys.get(key_id).ok_or(ErrorKind::InvalidKeyFormat)?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.validate_exp = true;
        validation.validate_nbf = true;
        validation.set_audience(&[audience]);
        validation.set_issuer(&[self.issuer.as_str()]);
        validation.set_required_spec_claims(&["exp", "iss", "aud"]);

        decode::<HashMap<String, Value>>(token, &signing_key.public_key, &validation).map_err(
            |error| error.into_kind()
        )
    }
}
