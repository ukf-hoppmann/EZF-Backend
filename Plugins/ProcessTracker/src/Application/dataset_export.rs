//! Application boundary for exporting process datasets.

use std::fmt;

/// Application input for the process dataset export use case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExportDatasetRequest {
    pub path: String,
    pub template: bool,
}

pub(crate) trait DatasetExportSource: Send + Sync {
    fn export_dataset(&self, user_id: &str, request: &ExportDatasetRequest) -> Result<u64, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExportDatasetError(pub String);

impl fmt::Display for ExportDatasetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ExportDatasetError {}

pub(crate) fn export_dataset_with(
    source: &dyn DatasetExportSource,
    user_id: &str,
    request: &ExportDatasetRequest
) -> Result<u64, ExportDatasetError> {
    source.export_dataset(user_id, request).map_err(ExportDatasetError)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeSource;

    impl DatasetExportSource for FakeSource {
        fn export_dataset(
            &self,
            user_id: &str,
            request: &ExportDatasetRequest
        ) -> Result<u64, String> {
            assert_eq!(user_id, "user-1");
            assert!(!request.template);
            Ok(3)
        }
    }

    #[test]
    fn service_returns_the_export_count() {
        let result = export_dataset_with(
            &FakeSource,
            "user-1",
            &(ExportDatasetRequest { path: "/tmp/export".to_owned(), template: false })
        ).expect("export count should be returned");

        assert_eq!(result, 3);
    }
}
