//! Activate or deactivate one process-value version.

use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SetProcessValueActiveStateRequest {
    pub process_value_id: Uuid,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct SetProcessValueActiveStateResult {
    pub process_value_id: Uuid,
    pub active: bool,
}

pub(crate) trait SetProcessValueActiveStateSource: Send + Sync {
    fn set_process_value_active_state(
        &self,
        request: &SetProcessValueActiveStateRequest
    ) -> Result<SetProcessValueActiveStateResult, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SetProcessValueActiveStateError {
    Source(String),
}

impl fmt::Display for SetProcessValueActiveStateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
        }
    }
}

impl std::error::Error for SetProcessValueActiveStateError {}

pub(crate) fn set_process_value_active_state_with(
    source: &dyn SetProcessValueActiveStateSource,
    request: &SetProcessValueActiveStateRequest
) -> Result<SetProcessValueActiveStateResult, SetProcessValueActiveStateError> {
    source
        .set_process_value_active_state(request)
        .map_err(SetProcessValueActiveStateError::Source)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl SetProcessValueActiveStateSource for FakeSource {
        fn set_process_value_active_state(
            &self,
            request: &SetProcessValueActiveStateRequest
        ) -> Result<SetProcessValueActiveStateResult, String> {
            Ok(SetProcessValueActiveStateResult {
                process_value_id: request.process_value_id,
                active: request.active,
            })
        }
    }

    #[test]
    fn application_service_delegates_the_requested_state() {
        let request = SetProcessValueActiveStateRequest {
            process_value_id: Uuid::from_u128(42),
            active: false,
        };

        let result = set_process_value_active_state_with(&FakeSource, &request)
            .expect("the source result should be returned");

        assert_eq!(result.process_value_id, request.process_value_id);
        assert!(!result.active);
    }
}
