/// Represents HTTP error responses emitted by the API layer.
///
/// The response body is always JSON and keeps the legacy `ApiError` field names so existing
/// clients can migrate without having to understand a new error envelope immediately.
///
/// A network error is never represented as a successful HTTP response. Successful route values
/// must be returned by the route itself (`Json<T>`, `String`, `Status`, ...).
use std::io::Cursor;

use rocket::{ http::{ ContentType, Status }, response::{ self, Responder, Response }, Request };
use rocket_okapi::{
    okapi::openapi3::{ RefOr, Responses },
    r#gen::OpenApiGenerator,
    response::OpenApiResponderInner,
    util::add_schema_response,
};

use crate::ApiHelper::ApiError::ApiError;

#[derive(Clone, Debug)]
pub enum NetworkResponse {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    InternalServerError(String),
}

impl NetworkResponse {
    fn status(&self) -> Status {
        match self {
            Self::BadRequest(_) => Status::BadRequest,
            Self::Unauthorized(_) => Status::Unauthorized,
            Self::Forbidden(_) => Status::Forbidden,
            Self::NotFound(_) => Status::NotFound,
            Self::Conflict(_) => Status::Conflict,
            Self::InternalServerError(_) => Status::InternalServerError,
        }
    }

    fn public_message(&self) -> String {
        match self {
            Self::InternalServerError(_) => "Internal server error".to_owned(),
            | Self::BadRequest(message)
            | Self::Unauthorized(message)
            | Self::Forbidden(message)
            | Self::NotFound(message)
            | Self::Conflict(message) => message.clone(),
        }
    }

    fn error_body(&self) -> ApiError {
        ApiError::new(self.public_message(), None)
    }
}

impl<'r> Responder<'r, 'static> for NetworkResponse {
    fn respond_to(self, _request: &'r Request<'_>) -> response::Result<'static> {
        let status = self.status();
        let body = self.error_body();
        let json = serde_json::to_string(&body).map_err(|_| Status::InternalServerError)?;

        Response::build()
            .status(status)
            .header(ContentType::JSON)
            .sized_body(json.len(), Cursor::new(json))
            .ok()
    }
}

impl OpenApiResponderInner for NetworkResponse {
    fn responses(generator: &mut OpenApiGenerator) -> rocket_okapi::Result<Responses> {
        let mut responses = Responses::default();
        let error_schema = generator.json_schema::<ApiError>();

        for (status, description) in [
            (400, "Invalid request"),
            (401, "Authentication required or failed"),
            (403, "Authenticated user is not authorized"),
            (404, "Resource not found"),
            (409, "Request conflicts with current state"),
            (500, "Internal server error"),
        ] {
            add_schema_response(&mut responses, status, "application/json", error_schema.clone())?;
            if let Some(RefOr::Object(response)) = responses.responses.get_mut(&status.to_string()) {
                response.description = description.to_owned();
            }
        }

        Ok(responses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_server_errors_are_sanitized_for_clients() {
        let response = NetworkResponse::InternalServerError(
            "database connection password=should-not-leak".to_owned()
        );

        let json = serde_json
            ::to_value(response.error_body())
            .expect("error body should be serializable");

        assert_eq!(json["userMessage"], "Internal server error");
        assert!(json["detailedMessage"].is_null());
    }

    #[test]
    fn client_errors_keep_their_public_message() {
        let response = NetworkResponse::BadRequest("Invalid patient filter".to_owned());
        let body = response.error_body();

        assert_eq!(body.userMessage, "Invalid patient filter");
        assert_eq!(body.detailedMessage, None);
    }
}
