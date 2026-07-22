/// Extracts the authenticated user ID from an authorization token.
///
/// # Arguments
///
/// * `token` - A result containing either an authorized token or a network response error
/// * `function_name` - The name of the calling function for logging purposes
///
/// # Returns
///
/// Returns `Ok(String)` containing the user ID if authentication is successful,
/// or `Err(NetworkResponse)` if the token is invalid or unauthorized.
///
/// # Side Effects
///
/// Logs the authorized user access using `LogAuthorizedUser`.
///
/// # Requires
///
/// This function is only available when the `login_required` feature is enabled.

/// Checks if a user has the required permissions.
///
/// # Arguments
///
/// * `token` - A result containing either an authorized token or a network response error
/// * `function_name` - The name of the calling function for logging purposes
///
/// # Returns
///
/// Returns `Ok((bool, String))` containing a tuple with:
/// - `bool` - Whether the user has the required permissions
/// - `String` - The user ID
///
/// Or `Err(NetworkResponse)` if the token is invalid or unauthorized.
///
/// # Side Effects
///
/// Logs either authorized or unauthorized user access based on the permission status.
///
/// # Requires
///
/// This function is only available when the `login_required` feature is enabled.

/// Retrieves the system user ID from the configuration.
///
/// # Returns
///
/// Returns a `String` containing the system user ID configured in the main configuration.
///
/// # Requires
///
/// This function is only available when the `no_login_required` feature is enabled.
#[cfg(feature = "login_required")]
use crate::ApiHelper::RequestGuards::NetworkResponse::NetworkResponse;
#[cfg(feature = "login_required")]
use crate::ApiHelper::RequestGuards::AuthorizeToken::AuthorizeToken;

#[cfg(feature = "login_required")]
pub(crate) fn authenticated_user_id(
    token: Result<&AuthorizeToken<'_>, &NetworkResponse>,
    function_name: &str
) -> Result<String, NetworkResponse> {
    let authorized = token.map_err(|e| e.clone())?;
    crate::RestApi::LogAuthorizedUser(function_name, &authorized.user);
    Ok(authorized.user.user_id.clone())
}

#[cfg(feature = "login_required")]
pub(crate) fn is_authorized(
    token: Result<&AuthorizeToken<'_>, &NetworkResponse>,
    function_name: &str
) -> Result<(bool, String), NetworkResponse> {
    let authorized = token.map_err(|e| e.clone())?;

    if authorized.permission {
        crate::RestApi::LogAuthorizedUser(function_name, &authorized.user);
    } else {
        crate::RestApi::LogNotAuthorizedUser(function_name, &authorized.user);
    }

    Ok((authorized.permission, authorized.user.user_id.clone()))
}

#[cfg(feature = "no_login_required")]
pub(crate) fn system_user_id() -> String {
    Infrastructure::MainSetup::MainConfigFactory::get_config().systemuser
}
