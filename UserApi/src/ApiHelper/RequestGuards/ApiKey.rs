use rocket::http::Status;
use rocket::request::{self, FromRequest, Outcome, Request};
use rocket_okapi::okapi::openapi3::{
    Object, SecurityRequirement, SecurityScheme, SecuritySchemeData,
};
use rocket_okapi::request::{OpenApiFromRequest, RequestHeaderInput};
use Infrastructure::MainSetup::MainConfigFactory;

/*
    This struct is a request guard for rocket
    It checks if the api key is valid
*/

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
            None => return Outcome::Error((Status::BadRequest, ApiKeyError::Missing)),

            Some(key) if isValid(key) => return Outcome::Success(ApiKey(key)),

            Some(_) => return Outcome::Error((Status::Unauthorized, ApiKeyError::Invalid)),
        }
    }
}

/*
    This function returns the open api request input for the api key
*/
impl<'r> OpenApiFromRequest<'r> for ApiKey<'r> {
    fn from_request_input(
        _gen: &mut rocket_okapi::gen::OpenApiGenerator,
        _name: String,
        _required: bool,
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
        Ok(RequestHeaderInput::Security(
            "ApiKeyAuth".to_string(),
            securityScheme,
            securityRequirement,
        ))
    }
}
