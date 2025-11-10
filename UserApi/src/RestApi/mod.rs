/// Logs information about an authorized user for a specific API function.
///
/// This function logs the user identifier and additional authorization details
/// at different log levels (Debug and Info) using the application's logging system.
/// The user information is extracted from the provided JWT token.
///
/// # Arguments
///
/// * `function` - The name of the API function being accessed.
/// * `token` - A reference to the JWT token containing user identification and authorization data.
///
/// # Example
///
/// ```rust
/// LogAuthorizedUser("get_user", &token);
/// ```
pub mod ApiDef;

pub(crate) fn LogAuthorizedUser<'r>(
    function: &'r str,
    token: &crate::ApiHelper::RequestGuards::JWToken::JwToken<'r>,
) {
    Common::Logging::Logger::Log::Dump(
        "User identifier {} for api function '{}' determined ...",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[&format!("\x1b[31m{}\x1b[0m", token.0 .0 .0,), function],
    );

    Common::Logging::Logger::Log::Dump(
        "Authorized for user: {}",
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Info,
        &[&format!(
            "\x1b[31m{} ({} {})\x1b[0m",
            token.0 .1 .0, token.0 .1 .1 .0, token.0 .1 .1 .1
        )],
    );
}
