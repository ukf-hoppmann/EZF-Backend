//! Shared identity contract for the debug-only Selenium/component-test authentication mode.
//!
//! The API session and the database user provisioned by BackendSrv must use the same values.
//! Keep this module behind the same feature/build gate as the synthetic login itself.

use UseCases::UserIdentity::Domain::UserCore::UserCore;

/// Stable authenticated-user identifier passed to UserIdentity persistence and plugin handlers.
pub const AUTHENTICATED_USER: &str = "component-test,component-test";
/// Username portion used by ProcessTracker and other persistence queries.
pub const USERNAME: &str = "component-test";
pub const GIVEN_NAME: &str = "Selenium";
pub const FAMILY_NAME: &str = "Component Test";
/// Stable database primary key used only when the component-test user is first inserted.
pub const DATABASE_USER_UUID: &str = "8d7f0e2a-0c1d-4c54-9f35-5b58c0a1e7a2";

/// Build the database user record corresponding to the synthetic component-test principal.
pub fn user_core() -> UserCore {
    UserCore {
        id: DATABASE_USER_UUID.to_owned(),
        user_id: USERNAME.to_owned(),
        user_name: USERNAME.to_owned(),
        first_name: GIVEN_NAME.to_owned(),
        last_name: FAMILY_NAME.to_owned(),
        api_key: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_user_matches_the_synthetic_component_test_identity() {
        let user = user_core();

        assert_eq!(AUTHENTICATED_USER, "component-test,component-test");
        assert_eq!(user.user_id, USERNAME);
        assert_eq!(user.user_name, USERNAME);
        assert_eq!(user.first_name, GIVEN_NAME);
        assert_eq!(user.last_name, FAMILY_NAME);
        assert_eq!(user.id, DATABASE_USER_UUID);
        assert!(user.id.parse::<uuid::Uuid>().is_ok());
        assert_eq!(user.api_key, None);
    }
}
