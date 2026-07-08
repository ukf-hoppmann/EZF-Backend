/// Represents a log entry sent from the UX (user experience) layer.
///
/// # Fields
/// - `logObject`: An optional JSON value containing additional log details.
/// - `logLevel`: The severity level of the log (e.g., "info", "error").
/// - `element`: An optional string identifying the UI element involved.
/// - `action`: An optional string describing the action performed.
/// - `message`: An optional message providing further context.
pub mod ApiDef;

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
