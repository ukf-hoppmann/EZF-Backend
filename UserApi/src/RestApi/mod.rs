/// A logging utility module for the REST API that provides authentication and user authorization logging.
///
/// This module contains structures and functions for logging user authentication events and API access.
///
/// # Structures
///
/// - [`LogFromUx`]: A serializable structure representing log data originating from the user interface,
///   containing optional log objects, log levels, element identifiers, actions, and messages.
///
/// # Functions
///
/// - [`LogAuthorizedUser`]: Logs successful user authorization for an API function.
///   Requires the `login_required` feature. Logs the user identifier and authorized user details
///   with ANSI red color formatting.
///
/// - [`LogNotAuthorizedUser`]: Logs failed user authorization attempts for an API function.
///   Requires the `login_required` feature. Logs the user identifier and unauthorized user details
///   with warning level and ANSI red color formatting.
///
/// # Features
///
/// - `login_required`: Enables authentication-related logging functions and imports.
///
/// # Note
///
/// Logging is emitted through the process-wide `log` facade and configured by the infrastructure startup layer.
/// User information in logs is formatted with ANSI escape codes for terminal color output.
#[allow(non_snake_case)]
pub(crate) mod auth;
pub(crate) mod query;
pub(crate) mod DynamicApi;
pub mod StaticApi;

use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LogFromUx {
    pub logObject: Option<serde_json::Value>,
    pub logLevel: String,
    pub element: Option<String>,
    pub action: Option<String>,
    pub message: Option<String>,
}

#[allow(non_snake_case)]
pub(crate) fn LogAuthorizedUser<'r>(
    function: &'r str,
    user: &AuthenticateToken,
    request_id: uuid::Uuid
) {
    log::debug!(target: crate::LOGGER_TARGET, "AUTHENTICATION_USER_RESOLVED request_id={} function={} user_id={}", request_id, function, format!("\x1b[31m{}\x1b[0m", user.user_id));

    log::info!(target: crate::LOGGER_TARGET, "AUTHORIZED request_id={} function={} user={}", request_id, function, format!("\x1b[31m{} ({} {})\x1b[0m", user.username, user.given_name, user.family_name));
}
