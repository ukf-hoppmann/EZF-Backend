//! Request guard and OpenAPI integration for API key authentication.
//!
//! This module defines:
//! - [`ApiKey`]: a Rocket request guard that extracts the `x-api-key` header.
//! - [`ApiKeyError`]: error states for missing or invalid keys.
//! - `FromRequest` implementation: validates the incoming key against the
//!   configured value from `MainConfigFactory`.
//! - `OpenApiFromRequest` implementation: registers an API-key security scheme
//!   (`ApiKeyAuth`) in the OpenAPI specification using the `x-api-key` header.
//!
//! Authentication behavior:
//! - Missing `x-api-key` header -> `400 Bad Request` with `ApiKeyError::Missing`.
//! - Present but invalid key -> `401 Unauthorized` with `ApiKeyError::Invalid`.
//! - Valid key -> request succeeds with `ApiKey`.
//!
//! # Security note
//! The OpenAPI description currently includes the configured API key value in
//! plain text. In production, avoid exposing secret values in generated docs.
use rocket::http::Status;
use rocket::request::{ self, FromRequest, Outcome, Request };
use rocket_okapi::okapi::openapi3::{
    Object,
    SecurityRequirement,
    SecurityScheme,
    SecuritySchemeData,
};
use rocket_okapi::request::{ OpenApiFromRequest, RequestHeaderInput };
use Infrastructure::MainSetup::MainConfigFactory;

#[derive(Debug)]
pub struct ApiKey<'r>(pub &'r str);

#[derive(Debug)]
pub enum ApiKeyError {
    Missing,
    Invalid,
}

fn getMyKey() -> String {
    let mainConfig = MainConfigFactory::getConfig();
    return mainConfig.apikey;
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for ApiKey<'r> {
    type Error = ApiKeyError;

    async fn from_request(request: &'r Request<'_>) -> request::Outcome<Self, Self::Error> {
        fn isValid(key: &str) -> bool {
            return key == getMyKey();
        }

        let apiKey = request.headers().get_one("x-api-key");

        match apiKey {
            None => {
                return Outcome::Error((Status::BadRequest, ApiKeyError::Missing));
            }

            Some(key) if isValid(key) => {
                return Outcome::Success(ApiKey(key));
            }

            Some(_) => {
                return Outcome::Error((Status::Unauthorized, ApiKeyError::Invalid));
            }
        }
    }
}

impl<'r> OpenApiFromRequest<'r> for ApiKey<'r> {
    #![allow(unused_variables)]
    fn from_request_input(
        r#gen: &mut rocket_okapi::r#gen::OpenApiGenerator,
        name: String,
        required: bool
    ) -> rocket_okapi::Result<rocket_okapi::request::RequestHeaderInput> {
        let myKey = getMyKey();

        let securityScheme = SecurityScheme {
            description: Some(format!("Requires an API key to access, key is: {}", myKey)),
            data: SecuritySchemeData::ApiKey {
                name: "x-api-key".to_string(),
                location: "header".to_string(),
            },
            extensions: Object::default(),
        };

        let mut securityRequirement = SecurityRequirement::new();
        securityRequirement.insert("ApiKeyAuth".to_string(), Vec::new());
        Ok(
            RequestHeaderInput::Security(
                "ApiKeyAuth".to_string(),
                securityScheme,
                securityRequirement
            )
        )
    }
}
