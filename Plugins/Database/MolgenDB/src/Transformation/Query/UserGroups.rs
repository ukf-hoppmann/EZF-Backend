/// Initializes the user groups configuration by fetching user data and updating the configuration.
///
/// # Arguments
///
/// * `expressions` - A vector of SQL query expressions as strings.
/// * `repository` - A mutable reference to a boxed `ResultDataRepository`.
/// * `transaction` - A reference to a database client implementing the `Client` trait.
///
/// # Returns
///
/// Returns a `Result` containing a vector of `DbState<DBUser>` on success, or a `WeldsError` on failure.
///
/// # Behavior
///
/// - Retrieves a query expression from the provided expressions.
/// - Creates a default instance of `UserGroupsConfig` using the `ConfigUsergroupFactory`.
/// - Fetches user data asynchronously using the query expression.
/// - If user data is found, updates the user groups configuration with the fetched users.
/// - Rebuilds the user groups configuration after insertion.
/// - Returns the fetched user groups.
///
/// # Errors
///
/// Returns an error if fetching user data fails or if the query expression cannot be retrieved.
use crate::{ Filtering::CachedFilterManager::SELECT_TABLE_PART, InternalData::users::DBUser };
use dyn_fmt::AsStrFormatExt;
use welds::{ Client, WeldsError };
use Common::{
    Database::MsSqlWorker::ReadAllTableDataForUserGroup,
    Helper::Functions::to_static_str,
};

const USER_TABLENAME: &'static str = "users";
const USERNAME_COLUMN: &'static str = "username";
const IN_SELECT_PART: &'static str = "SELECT {} FROM {}";

pub(crate) async fn CreateUserGroupIds(
    connector: &dyn Client
) -> anyhow::Result<String, WeldsError> {
    let elements;
    elements = to_static_str(IN_SELECT_PART.format(&[USERNAME_COLUMN, USER_TABLENAME]));

    let sqlSelectionHeader = SELECT_TABLE_PART.format(&[USER_TABLENAME, USERNAME_COLUMN, elements]);
    let userIdList = ReadAllTableDataForUserGroup::<DBUser>(&sqlSelectionHeader, connector).await?;

    let userIdList = userIdList
        .into_iter()
        .map(|u| u.id.clone())
        .collect::<Vec<_>>();

    let idList = userIdList
        .iter()
        .map(|x| format!("'{}'", x.to_string()))
        .collect::<Vec<_>>()
        .join(",");

    Ok(idList)
}
