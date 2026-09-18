//! Application boundary for reading the process instances assigned to one patient.

use Entities::Data::ProcessCore::Process;
use serde::{ Deserialize, Serialize };
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ListPatientProcessesRequest {
    pub patient_id: Uuid,
}

pub(crate) trait PatientProcessSource: Send + Sync {
    fn list_patient_processes(
        &self,
        user_id: &str,
        request: &ListPatientProcessesRequest
    ) -> Result<Vec<Process>, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListPatientProcessesError {
    Source(String),
    NotFound(Uuid),
}

impl fmt::Display for ListPatientProcessesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(error) => formatter.write_str(error),
            Self::NotFound(patient_id) => {
                write!(formatter, "no process values detected for patient '{patient_id}'")
            }
        }
    }
}

impl std::error::Error for ListPatientProcessesError {}

pub(crate) fn list_patient_processes_with(
    source: &dyn PatientProcessSource,
    user_id: &str,
    request: &ListPatientProcessesRequest
) -> Result<Vec<Process>, ListPatientProcessesError> {
    let processes = source
        .list_patient_processes(user_id, request)
        .map_err(ListPatientProcessesError::Source)?;

    if processes.is_empty() {
        return Err(ListPatientProcessesError::NotFound(request.patient_id));
    }

    Ok(processes)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource {
        processes: Vec<Process>,
    }

    impl PatientProcessSource for FakeSource {
        fn list_patient_processes(
            &self,
            user_id: &str,
            request: &ListPatientProcessesRequest
        ) -> Result<Vec<Process>, String> {
            assert_eq!(user_id, "user-1");
            assert_eq!(
                request.patient_id.to_string(),
                "11111111-1111-1111-1111-111111111111"
            );
            Ok(self.processes.clone())
        }
    }

    fn request() -> ListPatientProcessesRequest {
        ListPatientProcessesRequest {
            patient_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
        }
    }

    #[test]
    fn application_service_returns_source_result() {
        let result = list_patient_processes_with(
            &FakeSource {
                processes: vec![Process {
                    process_id: Some("process-1".to_owned()),
                    process_name: "Example".to_owned(),
                    ..Default::default()
                }],
            },
            "user-1",
            &request()
        ).expect("source result should be returned");

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].process_name, "Example");
    }

    #[test]
    fn empty_result_preserves_the_previous_not_found_semantics() {
        let error = list_patient_processes_with(
            &FakeSource { processes: Vec::new() },
            "user-1",
            &request()
        ).expect_err("an empty patient process list must be treated as not found");

        assert!(matches!(error, ListPatientProcessesError::NotFound(_)));
    }
}
