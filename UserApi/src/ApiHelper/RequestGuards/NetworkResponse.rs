/// Standardized HTTP response wrapper for API endpoints.
///
/// `NetworkResponse` provides a typed set of common response variants used by
/// Rocket handlers, each carrying a human-readable payload (`String`) and a
/// fixed HTTP status code:
///
/// - `Ok` → `200 OK`
/// - `Created` → `201 Created`
/// - `BadRequest` → `400 Bad Request`
/// - `Unauthorized` → `401 Unauthorized`
/// - `NotFound` → `404 Not Found`
/// - `ProxyRequired` → `407 Proxy Authentication Required`
/// - `Conflict` → `409 Conflict`
///
/// This enum derives `Responder`, allowing it to be returned directly from
/// route handlers.
///
/// OpenAPI integration is provided via `OpenApiResponderInner`; currently,
/// `responses` returns a default (empty) `Responses` object.
use rocket::response::Responder;
use rocket_okapi::{
    okapi::openapi3::Responses,
    r#gen::OpenApiGenerator,
    response::OpenApiResponderInner,
};

#[derive(Clone, Responder, Debug)]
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
