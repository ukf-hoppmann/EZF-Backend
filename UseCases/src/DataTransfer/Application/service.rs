//! Application service for dataset import/export operations.

use serde_json::Value;
use std::{ fmt, path::Path, sync::Arc };

/// Infrastructure port used by the application service to execute dataset operations.
pub trait DatasetTransferPort: Send + Sync {
    fn import_dataset(&self, user_id: &str, data: &Value, template: bool) -> Result<(), String>;

    fn export_dataset(&self, user_id: &str, path: &Path, template: bool) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatasetTransferError {
    Import(String),
    Export(String),
}

impl fmt::Display for DatasetTransferError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Import(error) => write!(formatter, "dataset import failed: {error}"),
            Self::Export(error) => write!(formatter, "dataset export failed: {error}"),
        }
    }
}

impl std::error::Error for DatasetTransferError {}

/// Application-facing service used by CLI/API composition roots.
#[derive(Clone)]
pub struct DatasetTransferService {
    port: Arc<dyn DatasetTransferPort>,
}

impl DatasetTransferService {
    pub fn new(port: Arc<dyn DatasetTransferPort>) -> Self {
        Self { port }
    }

    pub fn import_dataset(
        &self,
        user_id: &str,
        data: &Value,
        template: bool
    ) -> Result<(), DatasetTransferError> {
        self.port.import_dataset(user_id, data, template).map_err(DatasetTransferError::Import)
    }

    pub fn export_dataset(
        &self,
        user_id: &str,
        path: &Path,
        template: bool
    ) -> Result<(), DatasetTransferError> {
        self.port.export_dataset(user_id, path, template).map_err(DatasetTransferError::Export)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    struct FakePort;

    impl DatasetTransferPort for FakePort {
        fn import_dataset(
            &self,
            user_id: &str,
            data: &Value,
            template: bool
        ) -> Result<(), String> {
            assert_eq!(user_id, "user-1");
            assert_eq!(data["patient"], "123");
            assert!(!template);
            Ok(())
        }

        fn export_dataset(&self, user_id: &str, path: &Path, template: bool) -> Result<(), String> {
            assert_eq!(user_id, "user-1");
            assert_eq!(path, Path::new("/tmp/export.json"));
            assert!(template);
            Ok(())
        }
    }

    struct FailingPort;

    impl DatasetTransferPort for FailingPort {
        fn import_dataset(
            &self,
            _user_id: &str,
            _data: &Value,
            _template: bool
        ) -> Result<(), String> {
            Err("plugin unavailable".to_owned())
        }

        fn export_dataset(
            &self,
            _user_id: &str,
            _path: &Path,
            _template: bool
        ) -> Result<(), String> {
            Err("plugin timeout".to_owned())
        }
    }

    #[test]
    fn delegates_dataset_operations_to_the_injected_port() {
        let service = DatasetTransferService::new(Arc::new(FakePort));
        let data = serde_json::json!({"patient": "123"});

        service.import_dataset("user-1", &data, false).expect("import should succeed");
        service
            .export_dataset("user-1", Path::new("/tmp/export.json"), true)
            .expect("export should succeed");
    }

    #[test]
    fn preserves_import_and_export_errors() {
        let service = DatasetTransferService::new(Arc::new(FailingPort));
        let data = serde_json::json!({});

        assert_eq!(
            service.import_dataset("user-1", &data, false),
            Err(DatasetTransferError::Import("plugin unavailable".to_owned()))
        );
        assert_eq!(
            service.export_dataset("user-1", Path::new("/tmp/export.json"), false),
            Err(DatasetTransferError::Export("plugin timeout".to_owned()))
        );
    }
}
