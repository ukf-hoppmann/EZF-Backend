//! Shared application integration contract for process dataset transfer.
//!
//! This is not a Plugin-SDK contract. It describes the process-dataset capability exchanged
//! between the backend adapter and whichever Domain component implements that capability.
//! Endpoint identifiers and route bindings live here because they are part of this specific
//! application integration, not part of the generic plugin platform.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Current logical version of the process dataset-transfer integration contract.
///
/// This is independent of the Plugin manifest contract and the binary Plugin ABI.
pub const DATASET_TRANSFER_CONTRACT_VERSION: u32 = 1;

/// Stable operation identifiers used by the process dataset-transfer capability.
pub const DATASET_IMPORT_ENDPOINT_ID: &str = "import-dataset";
pub const DATASET_EXPORT_ENDPOINT_ID: &str = "export-dataset";

/// Current route bindings published by the implementation of this capability.
pub const DATASET_IMPORT_PATH: &str = "/importDataset";
pub const DATASET_EXPORT_PATH: &str = "/exportDataset";

/// Query parameter names used by the existing query-based integration transport.
pub const DATASET_IMPORT_DATA_QUERY_PARAMETER: &str = "data";
pub const DATASET_EXPORT_PATH_QUERY_PARAMETER: &str = "path";
pub const DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER: &str = "template";
pub const DATASET_TRANSFER_CONTRACT_VERSION_QUERY_PARAMETER: &str = "contractVersion";

/// Number of database rows affected by an import.
///
/// `serde(transparent)` deliberately preserves the existing JSON number on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DatasetImportResponse(pub u64);

/// Number of files written by an export.
///
/// `serde(transparent)` deliberately preserves the existing JSON number on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DatasetExportResponse(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatasetTransferContractError {
    JsonSerialization(String),
    InvalidBase64(String),
    InvalidJson(String),
    InvalidVersion(String),
    UnsupportedVersion { received: u32, supported: u32 },
}

impl fmt::Display for DatasetTransferContractError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::JsonSerialization(message) => {
                write!(formatter, "dataset JSON could not be serialized: {message}")
            }
            Self::InvalidBase64(message) => {
                write!(formatter, "dataset payload is not valid Base64: {message}")
            }
            Self::InvalidJson(message) => {
                write!(formatter, "decoded dataset payload is not valid JSON: {message}")
            }
            Self::InvalidVersion(value) => {
                write!(formatter, "dataset transfer contract version '{value}' is invalid")
            }
            Self::UnsupportedVersion { received, supported } => write!(
                formatter,
                "dataset transfer contract version {received} is not supported; supported version is {supported}"
            ),
        }
    }
}

impl std::error::Error for DatasetTransferContractError {}

/// Encodes a logical dataset as the Base64 JSON value expected by the legacy query transport.
pub fn encode_import_dataset(dataset: &Value) -> Result<String, DatasetTransferContractError> {
    let json = serde_json::to_vec(dataset).map_err(|error| {
        DatasetTransferContractError::JsonSerialization(error.to_string())
    })?;
    Ok(STANDARD.encode(json))
}

/// Decodes the Base64 JSON value received by the query-based import operation.
pub fn decode_import_dataset(encoded: &str) -> Result<Value, DatasetTransferContractError> {
    let bytes = STANDARD.decode(encoded.trim()).map_err(|error| {
        DatasetTransferContractError::InvalidBase64(error.to_string())
    })?;
    serde_json::from_slice(&bytes).map_err(|error| {
        DatasetTransferContractError::InvalidJson(error.to_string())
    })
}

/// Validates the optional contract version. Omitting it means version 1 for legacy callers.
pub fn validate_dataset_transfer_contract_version(
    raw_version: Option<&str>,
) -> Result<(), DatasetTransferContractError> {
    let Some(raw_version) = raw_version else {
        return Ok(());
    };
    let received = raw_version.parse::<u32>().map_err(|_| {
        DatasetTransferContractError::InvalidVersion(raw_version.to_owned())
    })?;
    if received == DATASET_TRANSFER_CONTRACT_VERSION {
        Ok(())
    } else {
        Err(DatasetTransferContractError::UnsupportedVersion {
            received,
            supported: DATASET_TRANSFER_CONTRACT_VERSION,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_payload_round_trips_as_base64_json() {
        let dataset = serde_json::json!({"process": {"name": "Example"}, "items": [1, 2]});
        let encoded = encode_import_dataset(&dataset).expect("dataset must encode");
        let decoded = decode_import_dataset(&encoded).expect("dataset must decode");
        assert_eq!(decoded, dataset);
    }

    #[test]
    fn import_payload_rejects_invalid_base64_and_json() {
        assert!(matches!(
            decode_import_dataset("!not-base64!"),
            Err(DatasetTransferContractError::InvalidBase64(_))
        ));
        let invalid_json = STANDARD.encode(b"not-json");
        assert!(matches!(
            decode_import_dataset(&invalid_json),
            Err(DatasetTransferContractError::InvalidJson(_))
        ));
    }

    #[test]
    fn omitted_contract_version_preserves_legacy_version_one() {
        assert!(validate_dataset_transfer_contract_version(None).is_ok());
        assert!(validate_dataset_transfer_contract_version(Some("1")).is_ok());
    }

    #[test]
    fn unsupported_or_invalid_contract_versions_are_rejected() {
        assert!(matches!(
            validate_dataset_transfer_contract_version(Some("2")),
            Err(DatasetTransferContractError::UnsupportedVersion { received: 2, supported: 1 })
        ));
        assert!(matches!(
            validate_dataset_transfer_contract_version(Some("next")),
            Err(DatasetTransferContractError::InvalidVersion(_))
        ));
    }

    #[test]
    fn response_newtypes_keep_the_existing_numeric_json_shape() {
        assert_eq!(serde_json::to_string(&DatasetImportResponse(7)).unwrap(), "7");
        assert_eq!(serde_json::to_string(&DatasetExportResponse(3)).unwrap(), "3");
    }
}
