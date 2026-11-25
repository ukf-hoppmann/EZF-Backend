/// Represents HTTP error responses emitted by the API layer.
///
/// The response body is always JSON and keeps the legacy `ApiError` field names so existing
/// clients can migrate without having to understand a new error envelope immediately.
///
/// A network error is never represented as a successful HTTP response. Successful route values
/// must be returned by the route itself (`Json<T>`, `String`, `Status`, ...).
use std::io::Cursor;
use schemars::JsonSchema;
use serde::Serialize;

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
    ServiceUnavailable {
        message: String,
        detailed_message: Option<String>,
    },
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
            Self::ServiceUnavailable { .. } => Status::ServiceUnavailable,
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
            | Self::Conflict(message)
            | Self::ServiceUnavailable { message, .. } => message.clone(),
        }
    }

    fn error_body(&self) -> ApiError {
        ApiError::new(self.public_message(), None)
    }

    fn serialized_body(&self) -> Result<String, serde_json::Error> {
        match self {
            Self::ServiceUnavailable { message, detailed_message } => {
                serde_json::to_string(
                    &(PluginDispatchOverloadBody {
                        status: 503,
                        code: PluginContracts::ApiContract::PLUGIN_OVERLOADED_CODE.to_owned(),
                        user_message: message.clone(),
                        detailed_message: detailed_message.clone(),
                    })
                )
            }
            _ => serde_json::to_string(&self.error_body()),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
struct PluginDispatchOverloadBody {
    status: u16,
    code: String,
    user_message: String,
    detailed_message: Option<String>,
}

impl<'r> Responder<'r, 'static> for NetworkResponse {
    fn respond_to(self, _request: &'r Request<'_>) -> response::Result<'static> {
        let status = self.status();
        let json = self.serialized_body().map_err(|_| Status::InternalServerError)?;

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
            (503, "Plugin dispatcher is at capacity"),
            (500, "Internal server error"),
        ] {
            let schema = if status == 503 {
                generator.json_schema::<PluginDispatchOverloadBody>()
            } else {
                error_schema.clone()
            };
            add_schema_response(&mut responses, status, "application/json", schema)?;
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
    fn service_unavailable_uses_the_shared_plugin_overload_envelope() {
        let response = NetworkResponse::ServiceUnavailable {
            message: PluginContracts::ApiContract::PLUGIN_OVERLOADED_USER_MESSAGE.to_owned(),
            detailed_message: Some(
                "api-dispatch-gate: capacity=1 active=1 rejected_total=1 tasks_admitted_total=1 tasks_started_total=1 tasks_completed_total=0 max_active=1".to_owned()
            ),
        };

        assert_eq!(response.status(), Status::ServiceUnavailable);
        assert_eq!(
            response.public_message(),
            PluginContracts::ApiContract::PLUGIN_OVERLOADED_USER_MESSAGE
        );
        let json: serde_json::Value = serde_json
            ::from_str(&response.serialized_body().unwrap())
            .unwrap();
        assert_eq!(json["status"], 503);
        assert_eq!(json["code"], PluginContracts::ApiContract::PLUGIN_OVERLOADED_CODE);
        assert_eq!(
            json["user_message"],
            PluginContracts::ApiContract::PLUGIN_OVERLOADED_USER_MESSAGE
        );
        assert!(json["detailed_message"].as_str().unwrap().starts_with("api-dispatch-gate:"));
    }

    #[test]
    fn client_errors_keep_their_public_message() {
        let response = NetworkResponse::BadRequest("Invalid patient filter".to_owned());
        let body = response.error_body();

        assert_eq!(body.userMessage, "Invalid patient filter");
        assert_eq!(body.detailedMessage, None);
    }
}
