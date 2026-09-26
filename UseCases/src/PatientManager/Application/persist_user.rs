//! Application boundary for persisting a user.
//!
//! The application layer owns the user-persistence contract used by the PatientManager migration
//! and deliberately does not depend on MolgenDB, Welds, or the legacy protocol/repository format.

use Entities::Data::UserCore::UserCore;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PersistUserRequest {
    pub is_system_user: bool,
    pub system_user: String,
    pub authenticated_user: String,
    pub user: UserCore,
}

pub(crate) trait UserPersistenceSource: Send + Sync {
    fn persist_user(&self, request: &PersistUserRequest) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PersistUserError {
    Source(String),
}

impl fmt::Display for PersistUserError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for PersistUserError {}

pub(crate) fn persist_user_with(
    source: &dyn UserPersistenceSource,
    request: &PersistUserRequest,
) -> Result<(), PersistUserError> {
    source
        .persist_user(request)
        .map_err(PersistUserError::Source)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl UserPersistenceSource for FakeSource {
        fn persist_user(&self, request: &PersistUserRequest) -> Result<(), String> {
            assert!(request.is_system_user);
            assert_eq!(request.system_user, "test_generator");
            assert_eq!(request.authenticated_user, "test_generator");
            assert_eq!(request.user.user_name, "test_generator");
            Ok(())
        }
    }

    #[test]
    fn application_service_delegates_to_source() {
        let request = PersistUserRequest {
            is_system_user: true,
            system_user: "test_generator".to_owned(),
            authenticated_user: "test_generator".to_owned(),
            user: UserCore {
                id: "11111111-1111-1111-1111-111111111111".to_owned(),
                user_name: "test_generator".to_owned(),
                first_name: "Test".to_owned(),
                last_name: "Generator".to_owned(),
                ..Default::default()
            },
        };

        persist_user_with(&FakeSource, &request).expect("source result should be returned");
    }

    struct FailingSource;

    impl UserPersistenceSource for FailingSource {
        fn persist_user(&self, _request: &PersistUserRequest) -> Result<(), String> {
            Err("database unavailable".to_owned())
        }
    }

    #[test]
    fn source_errors_are_preserved_by_the_application_boundary() {
        let request = PersistUserRequest {
            is_system_user: false,
            system_user: "system_user".to_owned(),
            authenticated_user: "john,subject".to_owned(),
            user: UserCore::default(),
        };

        let error = persist_user_with(&FailingSource, &request)
            .expect_err("source failure must not be swallowed");

        assert_eq!(error, PersistUserError::Source("database unavailable".to_owned()));
    }
}
