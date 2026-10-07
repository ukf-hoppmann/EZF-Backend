//! Composed PatientManager application service.
//!
//! This type is the runtime application boundary consumed by API/host layers. It owns only
//! application ports; concrete database adapters are supplied by the composition root.

use std::sync::Arc;

use crate::UserIdentity::Domain::UserCore::UserCore;

use super::{
    persist_user::{
        persist_user_with,
        PersistUserError,
        PersistUserRequest,
        UserPersistenceSource,
    },
};

#[derive(Clone)]
pub struct UserService {
    user_persistence_source: Arc<dyn UserPersistenceSource>,
}

impl UserService {
    pub fn new(user_persistence_source: Arc<dyn UserPersistenceSource>) -> Self {
        Self {
            user_persistence_source,
        }
    }

    pub fn persist_user(
        &self,
        authenticated_user: &str,
        is_system_user: bool,
        system_user: &str,
        user: UserCore
    ) -> Result<(), PersistUserError> {
        let request = PersistUserRequest {
            is_system_user,
            system_user: system_user.to_owned(),
            authenticated_user: authenticated_user.to_owned(),
            user,
        };
        persist_user_with(self.user_persistence_source.as_ref(), &request)
    }
}
