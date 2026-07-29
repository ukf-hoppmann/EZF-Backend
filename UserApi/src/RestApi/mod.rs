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
/// All logging functions utilize the Common logging infrastructure with Debug and Info/Warn level filters.
/// User information in logs is formatted with ANSI escape codes for terminal color output.
#[allow(non_snake_case)]
pub mod ApiDef;

pub(crate) mod auth;
pub(crate) mod handlers;
pub(crate) mod query;
pub(crate) mod response;
pub mod SnvLoad;

use schemars::JsonSchema;
use serde::{ Deserialize, Serialize };
#[cfg(feature = "login_required")]
use crate::ApiHelper::RequestGuards::AuthenticateToken::AuthenticateToken;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LogFromUx {
    pub logObject: Option<serde_json::Value>,
    pub logLevel: String,
    pub element: Option<String>,
    pub action: Option<String>,
    pub message: Option<String>,
}

#[cfg(feature = "login_required")]
#[allow(non_snake_case)]
pub(crate) fn LogAuthorizedUser<'r>(function: &'r str, user: &AuthenticateToken) {
    Common::Logging::Logger::Log::Dump(
        "User identifier {} for api function '{}' determined ...",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", user.user_id), function]
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!("\x1b[31m{} ({} {})\x1b[0m", user.username, user.given_name, user.family_name)]
    );
}

#[cfg(feature = "login_required")]
#[allow(non_snake_case)]
pub(crate) fn LogNotAuthorizedUser<'r>(function: &'r str, user: &AuthenticateToken) {
    Common::Logging::Logger::Log::Dump(
        "User identifier {} for api function '{}' not determined ...",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", user.user_id), function]
    );

    Common::Logging::Logger::Log::Dump(
        "Not authorized for user {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Warn,
        &[&format!("\x1b[31m{} ({} {})\x1b[0m", user.username, user.given_name, user.family_name)]
    );
}
