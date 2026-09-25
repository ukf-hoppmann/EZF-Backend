//! Application boundary for importing process datasets.

use serde::{ Deserialize, Serialize };
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ImportDatasetRequest {
    pub data: String,
    pub template: bool,
}

pub(crate) trait DatasetImportSource: Send + Sync {
    fn import_dataset(&self, user_id: &str, request: &ImportDatasetRequest) -> Result<u64, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportDatasetError(pub String);

impl fmt::Display for ImportDatasetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ImportDatasetError {}

pub(crate) fn import_dataset_with(
    source: &dyn DatasetImportSource,
    user_id: &str,
    request: &ImportDatasetRequest
) -> Result<u64, ImportDatasetError> {
    source.import_dataset(user_id, request).map_err(ImportDatasetError)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl DatasetImportSource for FakeSource {
        fn import_dataset(
            &self,
            user_id: &str,
            request: &ImportDatasetRequest
        ) -> Result<u64, String> {
            assert_eq!(user_id, "user-1");
            assert!(!request.template);
            Ok(3)
        }
    }

    #[test]
    fn service_returns_the_import_count() {
        let result = import_dataset_with(
            &FakeSource,
            "user-1",
            &(ImportDatasetRequest { data: String::default(), template: false })
        ).expect("import count should be returned");

        assert_eq!(result, 3);
    }
}
