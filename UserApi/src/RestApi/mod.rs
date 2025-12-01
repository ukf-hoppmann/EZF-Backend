/// Logs information about an authorized user for a specific API function.
///
/// This function logs two messages:
/// 1. The user identifier and the API function being accessed, at the debug level.
/// 2. The authorized user's details (including user name and additional info), at the info level.
///
/// # Arguments
/// * `function` - The name of the API function being accessed.
/// * `token` - A reference to the JWT token containing user identification information.
///
/// # Example
/// ```ignore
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
