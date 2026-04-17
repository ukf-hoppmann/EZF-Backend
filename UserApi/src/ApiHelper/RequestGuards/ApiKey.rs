/// Represents HTTP status codes as defined in RFC 7231 and other relevant RFCs.
///
/// This enum is used to indicate the result of an HTTP request, such as `200 OK`, `404 Not Found`, or `500 Internal Server Error`.
/// It provides a comprehensive set of status codes commonly used in HTTP responses.
///
/// # Examples
///
/// ```rust
/// use rocket::http::Status;
///
/// let ok = Status::Ok;
/// let not_found = Status::NotFound;
/// assert_eq!(ok.code, 200);
/// assert_eq!(not_found.reason, "Not Found");
/// ```
///
/// # See Also
/// - [RFC 7231: Hypertext Transfer Protocol (HTTP/1.1): Semantics and Content](https://tools.ietf.org/html/rfc7231)
/// - [MDN Web Docs: HTTP response status codes](https://developer.mozilla.org/en-US/docs/Web/HTTP/Status)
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
            println!("WARNING: API KEY IST FIX SET TO 1234");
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
        gen: &mut rocket_okapi::gen::OpenApiGenerator,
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
