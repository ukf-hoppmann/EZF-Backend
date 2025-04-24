pub(crate) mod UserAuthorization {
    use crate::ApiHelper::RequestGuards::Urls::OIUrlType;
    use dyn_fmt::AsStrFormatExt;
    use jsonwebtoken::{
        decode, decode_header,
        errors::ErrorKind,
        jwk::{AlgorithmParameters, JwkSet},
        DecodingKey, TokenData, Validation,
    };
    use rand::Rng;
    use reqwest::Url;
    use serde_json::{json, Value};
    use std::{collections::HashMap, str::FromStr};

    pub(crate) fn login() -> Url {
        let url = getUrl(&OIUrlType::LoginUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn logout() -> Url {
        let url = getUrl(&OIUrlType::LogoutUrl.to_string()).unwrap();
        Url::from_str(&url).unwrap()
    }

    pub(crate) fn decoder(jwt: &str) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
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
                    let mainConfig = crate::MainConfigFactory::getConfig();
                    let mut validation = Validation::new(header.alg);
                    validation.set_audience(&[mainConfig.oiaudienceid]);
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

    // pub(crate) fn to_value(jwtToken: &TokenData<HashMap<String, Value>>) -> Value {
    //     let mut jwtResult = JWT::default();
    //     for item in jwtToken.claims.iter() {
    //         jwtResult.claims.insert(item.0.clone(), item.1.clone());
    //     }

    //     if !jwtResult.claims.is_empty() {
    //         return serde_json::to_value(jwtResult.claims).unwrap();
    //     }

    //     Value::Null
    // }

    fn getUrl(urlType: &str) -> Option<String> {
        let test = urlType.parse::<OIUrlType>();
        if let Ok(query) = test {
            match query {
                OIUrlType::LoginUrl => {
                    let mainConfig = crate::MainConfigFactory::getConfig();

                    let mut rng = rand::rng();
                    let nonce = rng.random_range(10000000..99999999).to_string();

                    let url = mainConfig.oiloginaddr.format(&[
                        mainConfig.oiredirectendpoint,
                        mainConfig.oiaudienceid,
                        nonce,
                    ]);
                    return Some(url);
                }
                OIUrlType::LogoutUrl => {
                    let mainConfig = crate::MainConfigFactory::getConfig();
                    return Some(mainConfig.oilogoutaddr);
                }
            }
        }

        None
    }
}
