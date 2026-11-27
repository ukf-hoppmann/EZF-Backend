//! Request-scoped correlation for incoming HTTP requests.
//!
//! A fresh server-generated UUID is assigned before routing starts and remains attached to the
//! Rocket request for its complete lifetime. It is intentionally stored in Rocket's request-local
//! cache instead of thread-local storage: Tokio tasks can move between worker threads at every
//! await point.

use rocket::{
    Data,
    Request,
    Response,
    fairing::{ Fairing, Info, Kind },
    http::Header,
    request::{ FromRequest, Outcome },
};
use std::time::Instant;
use uuid::Uuid;

pub(crate) const REQUEST_ID_HEADER: &str = "X-Request-ID";

struct RequestCorrelationContext {
    request_id: Uuid,
    started_at: Instant,
}

impl RequestCorrelationContext {
    fn new() -> Self {
        Self {
            request_id: Uuid::new_v4(),
            started_at: Instant::now(),
        }
    }
}

fn context<'r>(request: &'r Request<'_>) -> &'r RequestCorrelationContext {
    request.local_cache(RequestCorrelationContext::new)
}

/// Returns the stable correlation ID assigned to this Rocket request.
///
/// Calling this from a request guard is safe even if a fairing did not initialize the context:
/// the request-local cache guarantees that the ID is generated at most once for this request.
pub(crate) fn request_id(request: &Request<'_>) -> Uuid {
    context(request).request_id
}

/// Request guard for route handlers that need the current correlation ID.
///
/// This avoids exposing Rocket's internal `Request` object as a handler argument while still
/// providing the exact ID assigned by the fairing.
#[derive(Debug, Clone, Copy)]
pub struct RequestCorrelationId(pub(crate) Uuid);

#[rocket::async_trait]
impl<'r> FromRequest<'r> for RequestCorrelationId {
    type Error = std::convert::Infallible;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        Outcome::Success(Self(request_id(request)))
    }
}

pub(crate) struct RequestCorrelation;

#[rocket::async_trait]
impl Fairing for RequestCorrelation {
    fn info(&self) -> Info {
        Info {
            name: "EZF request correlation",
            kind: Kind::Request | Kind::Response,
        }
    }

    async fn on_request(&self, request: &mut Request<'_>, _data: &mut Data<'_>) {
        let context = context(request);
        log::debug!(
            target: crate::LOGGER_TARGET,
            "API_REQUEST_STARTED request_id={} method={} path={}",
            context.request_id,
            request.method(),
            request.uri().path(),
        );
    }

    async fn on_response<'r>(&self, request: &'r Request<'_>, response: &mut Response<'r>) {
        let context = context(request);
        let request_id = context.request_id;
        let duration_us = context.started_at.elapsed().as_micros();
        let route = request
            .route()
            .and_then(|route| route.name.as_deref())
            .unwrap_or("unmatched");

        response.set_header(Header::new(REQUEST_ID_HEADER, request_id.to_string()));

        log::info!(
            target: crate::LOGGER_TARGET,
            "API_REQUEST_COMPLETED request_id={} method={} route={} path={} status={} duration_us={}",
            request_id,
            request.method(),
            route,
            request.uri().path(),
            response.status().code,
            duration_us,
        );
    }
}
