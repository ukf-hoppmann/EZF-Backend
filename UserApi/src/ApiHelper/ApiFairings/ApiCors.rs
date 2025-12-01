/// A Rocket fairing that adds CORS (Cross-Origin Resource Sharing) headers to all responses.
///
/// # Usage
/// Attach this fairing to your Rocket instance to enable CORS for your API.
///
/// The following headers are added to each response:
/// - `Access-Control-Allow-Credentials: true`
/// - `Access-Control-Allow-Headers: content-type, x-api-key`
/// - `Access-Control-Allow-Methods: POST, GET, PATCH, OPTIONS`
/// - `Access-Control-Allow-Origin: http://localhost:5173`
///
/// # Example
/// ```rust
/// use rocket::build;
/// use your_crate::addCors;
///
/// let rocket = build();
/// let rocket = addCors(rocket);
/// ```
use rocket::{
    fairing::{Fairing, Info, Kind},
    http::Header,
    Build, Request, Response, Rocket,
};

/*
    This struct is a fairing for rocket
    It adds cors headers to the response
*/
pub struct CORS;

#[rocket::async_trait]
impl Fairing for CORS {
    fn info(&self) -> Info {
        Info {
            name: "Add CORS headers to responses",
            kind: Kind::Response,
        }
    }

    async fn on_response<'r>(&self, _request: &'r Request<'_>, response: &mut Response<'r>) {
        response.set_header(Header::new("Access-Control-Allow-Credentials", "true"));
        response.set_header(Header::new(
            "Access-Control-Allow-Headers",
            "content-type, x-api-key",
        ));
        response.set_header(Header::new(
            "Access-Control-Allow-Methods",
            "POST, GET, PATCH, OPTIONS",
        ));
        response.set_header(Header::new(
            "Access-Control-Allow-Origin",
            "http://localhost:5173",
        ));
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
