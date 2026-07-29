/// Represents HTTP network responses with various status codes.
///
/// This enum encapsulates different HTTP response scenarios and their corresponding status codes.
/// It implements the `Responder` trait for Rocket, allowing it to be returned directly from route handlers.
/// It also implements `OpenApiResponderInner` for automatic OpenAPI/Swagger documentation generation.
///
/// # Variants
///
/// * `Ok(String)` - HTTP 200: Successful request with response body
/// * `Created(String)` - HTTP 201: Resource successfully created with response body
/// * `BadRequest(String)` - HTTP 400: Client request is invalid or malformed
/// * `Unauthorized(String)` - HTTP 401: Authentication is required or has failed
/// * `PaymentRequired(String)` - HTTP 402: Payment is required to access the resource
/// * `Forbidden(String)` - HTTP 403: Server refuses to fulfill an authorized request
/// * `NotFound(String)` - HTTP 404: Requested resource could not be found
/// * `ProxyRequired(String)` - HTTP 407: Proxy authentication is required
/// * `Conflict(String)` - HTTP 409: Request conflicts with current server state
///
/// # Example
///
/// ```ignore
/// #[get("/users/<id>")]
/// pub fn get_user(id: u32) -> NetworkResponse {
///     match find_user(id) {
///         Some(user) => NetworkResponse::Ok(user.to_json()),
///         None => NetworkResponse::NotFound("User not found".to_string()),
///     }
/// }
/// ```
use rocket::response::Responder;
use rocket_okapi::{
    okapi::openapi3::{RefOr, Responses},
    r#gen::OpenApiGenerator,
    response::OpenApiResponderInner,
    util::add_schema_response,
};

#[derive(Clone, Responder, Debug)]
pub enum NetworkResponse {
    #[response(status = 200)] Ok(String),
    #[response(status = 201)] Created(String),
    #[response(status = 400)] BadRequest(String),
    #[response(status = 401)] Unauthorized(String),
    #[response(status = 402)] PaymentRequired(String),
    #[response(status = 403)] Forbidden(String),
    #[response(status = 404)] NotFound(String),
    #[response(status = 407)] ProxyRequired(String),
    #[response(status = 409)] Conflict(String),
    #[response(status = 500)] InternalServerError(String),
}

impl OpenApiResponderInner for NetworkResponse {
    fn responses(generator: &mut OpenApiGenerator) -> rocket_okapi::Result<Responses> {
        let mut responses = Responses::default();
        let text_schema = generator.json_schema::<String>();
        for (status, description) in [
            (200, "Successful request"),
            (201, "Resource created"),
            (400, "Invalid request"),
            (401, "Authentication required or failed"),
            (402, "Payment required"),
            (403, "Authenticated user is not authorized"),
            (404, "Resource not found"),
            (407, "Proxy authentication required"),
            (409, "Request conflicts with current state"),
            (500, "Internal server error"),
        ] {
            add_schema_response(
                &mut responses,
                status,
                "text/plain",
                text_schema.clone(),
            )?;
            if let Some(RefOr::Object(response)) =
                responses.responses.get_mut(&status.to_string())
            {
                response.description = description.to_owned();
            }
        }
        Ok(responses)
    }
}
