//! MolgenDB adapter for the UserIdentity user-persistence source port.
//!
//! This is the active UserIdentity user-persistence adapter. The former `SINGLEUSER`
//! MolgenDB transformation has been removed.
use DatabaseContracts::{ DatabaseParameter, DatabaseRequest, DatabaseValue, ExecuteRequest };
use UseCases::UserIdentity::{
    Application::persist_user::{ PersistUserRequest, UserPersistenceSource },
    Domain::UserCore::UserCore,
};
use rust_embed::RustEmbed;
use uuid::Uuid;
use crate::UserIdentity::support::read_sql_asset;
use std::sync::Arc;
use PluginHost::PluginHostInstance::PluginHostInstance;

#[derive(RustEmbed)]
#[folder = "src/UserIdentity/sql/"]
struct SqlAssets;

const PERSIST_USER_SQL: &str = "persist_user.sql";

//#[derive(Debug)]
pub(crate) struct MolgenUserPersistence {
    plugin_host: Arc<PluginHostInstance>,
}

impl MolgenUserPersistence {
    pub(crate) fn new(plugin_host: Arc<PluginHostInstance>) -> Self {
        Self { plugin_host }
    }
}

fn user_id(user: &UserCore) -> Result<Uuid, String> {
    user.id.parse::<Uuid>().map_err(|error| format!("user id is not a valid UUID: {error}"))
}

fn build_execute_request(request: &PersistUserRequest) -> Result<ExecuteRequest, String> {
    let statement = read_sql_asset::<SqlAssets>(PERSIST_USER_SQL).ok_or_else(||
        format!("UserIdentity SQL asset '{PERSIST_USER_SQL}' is missing")
    )?;

    let effective_username = if request.is_system_user {
        request.system_user.as_str()
    } else {
        request.authenticated_user.as_str()
    };

    let id = user_id(&request.user)?;
    let api_key = Uuid::new_v4().to_string();

    Ok(ExecuteRequest {
        statement,
        parameters: vec![
            DatabaseParameter::new(DatabaseValue::Text(request.system_user.clone())),
            DatabaseParameter::new(DatabaseValue::Text(effective_username.to_owned())),
            DatabaseParameter::new(DatabaseValue::Bool(request.is_system_user)),
            DatabaseParameter::new(DatabaseValue::Uuid(id)),
            DatabaseParameter::new(DatabaseValue::Text(request.user.first_name.clone())),
            DatabaseParameter::new(DatabaseValue::Text(request.user.last_name.clone())),
            DatabaseParameter::new(DatabaseValue::Text(api_key))
        ],
    })
}

impl UserPersistenceSource for MolgenUserPersistence {
    fn persist_user(&self, request: &PersistUserRequest) -> Result<(), String> {
        crate::Datasource::DatabaseExecutor::execute_statement_with_host(
            &self.plugin_host,
            DatabaseRequest::Execute(build_execute_request(request)?),
            "user persistence"
        )
    }
}

#[cfg(test)]
mod tests {
    use UseCases::UserIdentity::Domain::UserCore::UserCore;
    use super::*;

    fn request(is_system_user: bool) -> PersistUserRequest {
        PersistUserRequest {
            is_system_user,
            system_user: "system_generator".to_owned(),
            authenticated_user: "jane,subject-123".to_owned(),
            user: UserCore {
                id: "11111111-1111-1111-1111-111111111111".to_owned(),
                user_id: "subject-123".to_owned(),
                user_name: "jane".to_owned(),
                first_name: "Jane".to_owned(),
                last_name: "Doe".to_owned(),
                api_key: Some("legacy-value-is-ignored".to_owned()),
            },
        }
    }

    #[test]
    fn builds_system_user_execute_request() {
        let execute = build_execute_request(&request(true)).expect(
            "embedded user persistence SQL must exist"
        );

        assert_eq!(execute.parameters.len(), 7);
        assert!(
            matches!(&execute.parameters[0].value, DatabaseValue::Text(value) if value == "system_generator")
        );
        assert!(
            matches!(&execute.parameters[1].value, DatabaseValue::Text(value) if value == "system_generator")
        );
        assert!(matches!(&execute.parameters[2].value, DatabaseValue::Bool(true)));
        assert!(
            matches!(&execute.parameters[3].value, DatabaseValue::Uuid(value) if value.to_string() == "11111111-1111-1111-1111-111111111111")
        );
        assert!(
            matches!(&execute.parameters[4].value, DatabaseValue::Text(value) if value == "Jane")
        );
        assert!(
            matches!(&execute.parameters[5].value, DatabaseValue::Text(value) if value == "Doe")
        );
        assert!(
            matches!(&execute.parameters[6].value, DatabaseValue::Text(value) if value.len() == 36)
        );
        assert!(execute.statement.contains("UPDATE users"));
        assert!(execute.statement.contains("INSERT INTO users"));
        assert!(execute.statement.contains("LEFT(username"));
        assert!(!execute.statement.contains("COMMIT TRANSACTION"));
    }

    #[test]
    fn builds_regular_user_with_authenticated_username() {
        let execute = build_execute_request(&request(false)).expect(
            "embedded user persistence SQL must exist"
        );

        assert!(
            matches!(&execute.parameters[0].value, DatabaseValue::Text(value) if value == "system_generator")
        );
        assert!(
            matches!(&execute.parameters[1].value, DatabaseValue::Text(value) if value == "jane,subject-123")
        );
        assert!(matches!(&execute.parameters[2].value, DatabaseValue::Bool(false)));
    }

    #[test]
    fn invalid_user_id_is_rejected_before_database_access() {
        let mut request = request(false);
        request.user.id = "not-a-uuid".to_owned();

        let error = build_execute_request(&request).expect_err(
            "invalid user IDs must be rejected before database access"
        );

        assert!(error.contains("user id is not a valid UUID"));
    }
}
