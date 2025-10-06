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
use crate::{
    DataAccess::SqlScripts::GetQueryExpression,
    Filtering::CachedFilterManager::{USERNAME_COLUMN, USER_TABLENAME},
    InternalData::users::DBUser,
    Transformation::Query::{IN_SELECT_PART, SELECT_TABLE_PART},
};
use dyn_fmt::AsStrFormatExt;
use welds::{state::DbState, Client, WeldsError};
use Common::{
    Database::MsSqlWorker::{fetchDataAsync, ReadAllTableDataForUserGroup},
    Helper::Functions::to_static_str,
};
use Entities::{
    Data::{
        ConfigMapper::MappingKey,
        UserGroupsConfigCore::{UserGroupsConfig, UserGroupsConfigCore, ROLE_HUMGEN, ROLE_ONCO},
    },
    Interfaces::IData::IData,
    Repositories::ConfigUserGroupRepository::ConfigUserGroupRepository,
};
use Infrastructure::MainSetup::ConfigUsergroupFactory;

pub(crate) async fn CreateUserGroupIds(
    usergroupSupport: bool,
    workingUser: &str,
    connector: &dyn Client,
) -> anyhow::Result<String, WeldsError> {
    let elements;
    if usergroupSupport {
        elements = to_static_str(ConfigUsergroupFactory::CreateUsernameListFromUserGroups(
            workingUser,
        ));
    } else {
        elements = to_static_str(IN_SELECT_PART.format(&[USERNAME_COLUMN, USER_TABLENAME]));
    }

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

pub(crate) async fn InitUserGroupsConfiguration(
    expressions: &Vec<String>,
    repository: &mut Box<ConfigUserGroupRepository>,
    transaction: &dyn Client,
) -> anyhow::Result<Vec<DbState<DBUser>>, WeldsError> {
    let ref expression = GetQueryExpression(expressions[0].as_str()).unwrap();
    ConfigUsergroupFactory::createInstance(&UserGroupsConfig::default());

    let userGroups =
        fetchDataAsync::<DBUser>(expression, &[&"AD".to_string()], transaction).await?;

    if !userGroups.is_empty() {
        let ref mut usergroups = ConfigUsergroupFactory::getConfigUserGroups();
        for userGroup in userGroups.iter() {
            let username = userGroup.username.as_ref().unwrap().to_string();
            let parts = username.split(',').collect::<Vec<&str>>();
            let ident = format!("{},{}", parts[0], parts[1]);
            let group = to_static_str(parts.last().unwrap().to_string());
            match group {
                ROLE_ONCO => {
                    usergroups
                        .onco_users
                        .insert(MappingKey { key: ident.clone() }, group.to_string());
                }
                ROLE_HUMGEN => {
                    usergroups
                        .humgen_users
                        .insert(MappingKey { key: ident }, group.to_string());
                }
                _ => {}
            }
        }
        if ConfigUsergroupFactory::rebuildUserGroups(usergroups, true) {
            let mut configCore = UserGroupsConfigCore::default();
            configCore.userGroupsConfig = usergroups.clone();
            repository
                .settingsMap
                .insert(configCore.getType(), Box::new(configCore));
        }
    }

    Ok(userGroups)
}
