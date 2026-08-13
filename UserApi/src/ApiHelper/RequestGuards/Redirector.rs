/// A redirect response builder for Rocket that handles HTTP redirects with various status codes.
///
/// `Redirector` provides a convenient way to create redirect responses with different HTTP status codes.
/// It wraps a status code and an optional URI reference, and implements `Responder` to be used directly
/// in Rocket route handlers.
///
/// # Examples
///
/// ```ignore
/// // Redirect with 303 See Other
/// Ok(Redirector::to("/new-path"))
///
/// // Permanent redirect with 308
/// Ok(Redirector::permanent("/moved-location"))
///
/// // Temporary redirect with 307
/// Ok(Redirector::temporary("/temporary-location"))
/// ```
///
/// # Status Codes
///
/// - `to()`: 303 See Other
/// - `temporary()`: 307 Temporary Redirect
/// - `permanent()`: 308 Permanent Redirect
/// - `found()`: 302 Found
/// - `moved()`: 301 Moved Permanently
///
/// # Errors
///
/// If the URI conversion fails, the `Redirector` will respond with a 500 Internal Server Error
/// and log an error message when the response is rendered.
use rocket::http::uri::Reference;
use rocket::http::Status;
use rocket::response::{ self, Responder };
use rocket::{ error, Request, Response };

#[derive(Debug)]
pub struct Redirector(Status, Option<Reference<'static>>);

impl Redirector {
    pub fn to<U: TryInto<Reference<'static>>>(uri: U) -> Redirector {
        Redirector(Status::SeeOther, uri.try_into().ok())
    }

    pub fn temporary<U: TryInto<Reference<'static>>>(uri: U) -> Redirector {
        Redirector(Status::TemporaryRedirect, uri.try_into().ok())
    }

    pub fn permanent<U: TryInto<Reference<'static>>>(uri: U) -> Redirector {
        Redirector(Status::PermanentRedirect, uri.try_into().ok())
    }

    pub fn found<U: TryInto<Reference<'static>>>(uri: U) -> Redirector {
        Redirector(Status::Found, uri.try_into().ok())
    }

    pub fn moved<U: TryInto<Reference<'static>>>(uri: U) -> Redirector {
        Redirector(Status::MovedPermanently, uri.try_into().ok())
    }
}

impl<'r> Responder<'r, 'static> for Redirector {
    fn respond_to(self, _: &'r Request<'_>) -> response::Result<'static> {
        if let Some(uri) = self.1 {
            Response::build().status(self.0).raw_header("Location", uri.to_string()).ok()
        } else {
            error!("Invalid URI used for redirect.");
            Err(Status::InternalServerError)
        }
    }
}
