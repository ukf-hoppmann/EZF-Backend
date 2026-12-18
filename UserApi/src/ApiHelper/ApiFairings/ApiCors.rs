/// A Rocket fairing that adds Cross-Origin Resource Sharing (CORS) headers to all responses.
///
/// This fairing inspects incoming requests for the `Origin` header and, if the origin is allowed
/// (as specified in the application's configuration), sets the appropriate CORS headers on the response:
/// - `Access-Control-Allow-Origin`
/// - `Access-Control-Allow-Credentials`
/// - `Access-Control-Allow-Headers`
/// - `Access-Control-Allow-Methods`
/// - `Vary: Origin` (to prevent caches from mixing responses across origins)
///
/// For preflight (OPTIONS) requests from disallowed origins, the response status is set to `403 Forbidden`.
///
/// # Configuration
/// Allowed origins are read from the request-scoped `AppState`.
use rocket::{ fairing::{ Fairing, Info, Kind }, http::Header, Build, Request, Response, Rocket };
use crate::ApiHelper::AppState::AppState;

pub struct CORS;

#[rocket::async_trait]
impl Fairing for CORS {
    fn info(&self) -> Info {
        Info {
            name: "Add CORS headers to responses",
            kind: Kind::Response,
        }
    }

    async fn on_response<'r>(&self, request: &'r Request<'_>, response: &mut Response<'r>) {
        response.set_header(Header::new("Access-Control-Allow-Credentials", "true"));
        response.set_header(Header::new("Access-Control-Allow-Headers", "content-type, x-api-key, last-event-id"));
        response.set_header(Header::new("Access-Control-Expose-Headers", "X-Request-ID"));
        response.set_header(
            Header::new("Access-Control-Allow-Methods", "POST, GET, PATCH, OPTIONS")
        );
        if request.method() == rocket::http::Method::Get &&
            request.uri().path().as_str().trim_end_matches('/').ends_with("/events")
        {
            // Avoid intermediary buffering/caching of an open Server-Sent Events response.
            response.set_header(Header::new("Cache-Control", "no-cache, no-transform"));
            response.set_header(Header::new("X-Accel-Buffering", "no"));
        }

        let allowed_origins = request
            .rocket()
            .state::<AppState>()
            .map(|state| state.config().allowedOrigins.clone())
            .unwrap_or_default();

        if let Some(origin) = request.headers().get_one("Origin") {
            if allowed_origins.iter().any(|o| o.eq(origin)) {
                response.set_header(Header::new("Access-Control-Allow-Origin", origin));
                // Prevent caches from mixing responses across different origins.
                response.set_header(Header::new("Vary", "Origin"));
            } else {
                // For disallowed origins, do not set ACAO. Optionally, make the failure explicit for preflights.
                if request.method() == rocket::http::Method::Options {
                    response.set_status(rocket::http::Status::Forbidden);
                }
            }
        }
    }
}

/*
    This function adds the cors fairing to the rocket server
    It returns a rocket server
*/
pub fn addCors(mut api: Rocket<Build>) -> Rocket<Build> {
    api = api.attach(CORS);
    return api;
}
