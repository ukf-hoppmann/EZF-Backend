/// # API Key Guard for Request Authentication
///
/// This module provides a request guard that validates API keys from incoming HTTP requests.
/// It implements Rocket's `FromRequest` trait to extract and validate the `x-api-key` header.
///
/// ## Structures
///
/// - `ApiKey<'r>`: A request guard that holds a valid API key string reference
/// - `ApiKeyError`: An enum representing possible API key validation errors
///   - `Missing`: The `x-api-key` header was not provided
///   - `Invalid`: The provided API key does not match the configured key
///
/// ## Behavior
///
/// When a request is processed:
/// 1. The guard extracts the `x-api-key` header from the request
/// 2. If missing, returns a 400 Bad Request with `ApiKeyError::Missing`
/// 3. If present, compares it against the configured API key from `MainConfigFactory`
/// 4. If valid, returns `Outcome::Success` with the API key
/// 5. If invalid, returns a 401 Unauthorized with `ApiKeyError::Invalid`
///
/// ## OpenAPI Integration
///
/// The `OpenApiFromRequest` implementation automatically documents the API key requirement
/// in OpenAPI/Swagger documentation, exposing the security scheme configuration and
/// the current API key value in the schema.
///
/// ## Usage
///
/// Use `ApiKey` as a request guard parameter in Rocket handler functions to enforce
/// API key authentication on protected endpoints.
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
    let mainConfig = MainConfigFactory::get_config();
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
