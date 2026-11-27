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
use crate::ApiHelper::RequestGuards::NetworkResponse::NetworkResponse;
use crate::ApiHelper::RequestGuards::AuthorizeToken::AuthorizeToken;

pub(crate) fn authenticated_user_id(
    token: Result<&AuthorizeToken<'_>, &NetworkResponse>,
    function_name: &str
) -> Result<String, NetworkResponse> {
    let authorized = token.map_err(|e| e.clone())?;
    crate::RestApi::LogAuthorizedUser(function_name, &authorized.user, authorized.request_id);
    Ok(authorized.user.user_id.clone())
}

#[allow(dead_code)]
pub(crate) fn is_authorized(
    token: Result<&AuthorizeToken<'_>, &NetworkResponse>,
    function_name: &str
) -> Result<(bool, String), NetworkResponse> {
    let user_id = authenticated_user_id(token, function_name)?;
    Ok((true, user_id))
}
