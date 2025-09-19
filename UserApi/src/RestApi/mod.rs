/// Logs information about an authorized user for a REST API function.
///
/// This function records debug and info level logs containing the user's identity and authorization details,
/// including colored output for better visibility in the logs.
///
/// # Arguments
///
/// * `function` - The name of the REST API function being accessed.
/// * `token` - A reference to a JWT token containing user identity and authorization information.
///
/// # Example
///
/// ```rust
/// LogAuthorizedUser("<rest api function name>", &token);
/// ```
pub mod ApiDef;
pub mod UiApi;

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
