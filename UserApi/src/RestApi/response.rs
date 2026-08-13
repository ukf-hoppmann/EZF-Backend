/// Module for converting Rust `Result` types into JSON responses suitable for HTTP serialization.
///
/// This module provides utility functions that transform `Result` types into Rocket `Json` responses,
/// handling both successful operations and error cases. It integrates with the persistence layer,
/// extracting and formatting error data for API responses.
///
/// # Functions
/// - `json_optional`: Converts a generic `Result<T, E>` into `Json<Option<T>>`, discarding error information
/// - `persist_error`: Processes persistence layer results, extracting embedded error data from successful responses
///   or wrapping explicit errors for JSON serialization
///
/// # Type Parameters
/// Uses types from the `Entities::Data` module, particularly `ErrorData` and `PersistData` for
/// structured error and persistence response handling.
use Entities::Data::{ Error::ErrorData, PersistCore::PersistData };
use rocket::serde::json::Json;

pub(crate) fn json_optional<T, E>(result: Result<T, E>) -> Json<Option<T>> {
    Json(result.ok())
}

pub(crate) fn persist_error(result: Result<PersistData, ErrorData>) -> Json<Option<ErrorData>> {
    match result {
        Ok(value) => Json(value.error),
        Err(error) => Json(Some(error)),
    }
}
