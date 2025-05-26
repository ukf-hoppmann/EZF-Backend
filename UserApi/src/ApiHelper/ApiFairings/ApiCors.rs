/// This module imports necessary types from the `rocket` crate to implement CORS (Cross-Origin Resource Sharing)
/// fairings for a Rocket web application. It brings in the `Fairing` trait, `Info`, and `Kind` for fairing
/// configuration, as well as HTTP `Header` manipulation, and core types such as `Build`, `Request`, `Response`,
/// and `Rocket` for request/response lifecycle handling.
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

        // response.set_header(Header::new("access-control-expose-headers", "Set-Cookie"));
        // response.set_header(Header::new("Access-Control-Allow-Origin", "*"));
        // response.set_header(Header::new("Vary", "Origin"));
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
