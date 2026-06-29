/// Represents common network-related HTTP responses for API endpoints.
///
/// This enum is used to standardize the API's response types and status codes,
/// making it easier to handle and document various outcomes in Rocket-based applications.
///
/// # Variants
/// - `Created(String)`: Indicates a successful creation of a resource (HTTP 201).
/// - `BadRequest(String)`: Indicates a malformed request or validation error (HTTP 400).
/// - `Unauthorized(String)`: Indicates authentication is required or has failed (HTTP 401).
/// - `NotFound(String)`: Indicates the requested resource could not be found (HTTP 404).
/// - `ProxyRequired(String)`: Indicates that a proxy is required to access the resource (HTTP 407).
/// - `Conflict(String)`: Indicates a conflict with the current state of the resource (HTTP 409).
///
/// This enum also implements [`OpenApiResponderInner`] for integration with `rocket_okapi`
/// to facilitate OpenAPI documentation generation.
use rocket::response::Responder;
use rocket_okapi::{
    okapi::openapi3::Responses,
    r#gen::OpenApiGenerator,
    response::OpenApiResponderInner,
};

#[derive(Responder, Debug)]
pub enum NetworkResponse {
    #[response(status = 200)] Ok(String),
    #[response(status = 201)] Created(String),
    #[response(status = 400)] BadRequest(String),
    #[response(status = 401)] Unauthorized(String),
    #[response(status = 404)] NotFound(String),
    #[response(status = 407)] ProxyRequired(String),
    #[response(status = 409)] Conflict(String),
}

impl OpenApiResponderInner for NetworkResponse {
    fn responses(_gen: &mut OpenApiGenerator) -> rocket_okapi::Result<Responses> {
        Ok(Responses::default())
    }
}
