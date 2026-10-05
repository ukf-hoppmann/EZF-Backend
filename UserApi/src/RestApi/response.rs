/// Utilities for converting application results into JSON response bodies.
use rocket::serde::json::Json;

pub(crate) fn json_optional<T, E>(result: Result<T, E>) -> Json<Option<T>> {
    Json(result.ok())
}

pub(crate) fn json_error<T, E>(result: Result<T, E>) -> Json<Option<E>> {
    Json(result.err())
}
