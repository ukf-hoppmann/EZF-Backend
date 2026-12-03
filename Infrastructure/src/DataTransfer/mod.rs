//! Concrete infrastructure adapter for dataset import/export through an explicit PluginHostInstance.

use PluginContracts::ApiContract::{
    PluginEndpointRequest,
    PluginEndpointResponse,
    PluginHttpMethod,
    PluginPrincipal,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use ProcessDatasetContracts::DatasetTransferContract::{
    DATASET_IMPORT_ENDPOINT_ID,
    DATASET_IMPORT_PATH,
    DATASET_EXPORT_ENDPOINT_ID,
    DATASET_EXPORT_PATH,
    DATASET_IMPORT_DATA_QUERY_PARAMETER,
    DATASET_EXPORT_PATH_QUERY_PARAMETER,
    DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER,
    DATASET_TRANSFER_CONTRACT_VERSION_QUERY_PARAMETER,
    DATASET_TRANSFER_CONTRACT_VERSION,
    DatasetImportResponse,
    DatasetExportResponse,
    encode_import_dataset,
};
use std::{ path::Path, sync::Arc };
use PluginHost::PluginHostInstance::PluginHostInstance;
use UseCases::DataTransfer::Application::service::{ DatasetTransferPort, DatasetTransferService };

struct ProcessDatasetTransferAdapter {
    plugin_host: Arc<PluginHostInstance>,
}

impl DatasetTransferPort for ProcessDatasetTransferAdapter {
    fn import_dataset(&self, user_id: &str, data: &Value, template: bool) -> Result<(), String> {
        let payload = encode_import_dataset(data).map_err(|error| error.to_string())?;
        let inner_query = format!(
            "{}={}&{}={}&{}={}",
            DATASET_IMPORT_DATA_QUERY_PARAMETER,
            urlencoding::encode(&payload),
            DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER,
            template,
            DATASET_TRANSFER_CONTRACT_VERSION_QUERY_PARAMETER,
            DATASET_TRANSFER_CONTRACT_VERSION,
        );
        let request = PluginEndpointRequest {
            request_id: None,
            endpoint_id: DATASET_IMPORT_ENDPOINT_ID.to_owned(),
            method: PluginHttpMethod::Post,
            raw_path: DATASET_IMPORT_PATH.to_owned(),
            base_path: "/".to_owned(),
            raw_query: Some(inner_query),
            content_type: None,
            body: Vec::new(),
            principal: principal(user_id),
        };

        let _response: DatasetImportResponse = execute(
            &self.plugin_host,
            request,
            "Dataset import failed",
        )?;
        Ok(())
    }

    fn export_dataset(&self, user_id: &str, path: &Path, template: bool) -> Result<(), String> {
        let path_value = path.to_string_lossy();
        let inner_query = format!(
            "{}={}&{}={}&{}={}",
            DATASET_EXPORT_PATH_QUERY_PARAMETER,
            urlencoding::encode(path_value.as_ref()),
            DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER,
            template,
            DATASET_TRANSFER_CONTRACT_VERSION_QUERY_PARAMETER,
            DATASET_TRANSFER_CONTRACT_VERSION,
        );
        let request = PluginEndpointRequest {
            request_id: None,
            endpoint_id: DATASET_EXPORT_ENDPOINT_ID.to_owned(),
            method: PluginHttpMethod::Get,
            raw_path: DATASET_EXPORT_PATH.to_owned(),
            base_path: "/".to_owned(),
            raw_query: Some(inner_query),
            content_type: None,
            body: Vec::new(),
            principal: principal(user_id),
        };

        let _response: DatasetExportResponse = execute(
            &self.plugin_host,
            request,
            "Dataset export failed",
        )?;
        Ok(())
    }
}

fn principal(user_id: &str) -> PluginPrincipal {
    PluginPrincipal {
        user_id: user_id.to_owned(),
        username: user_id.to_owned(),
        given_name: String::new(),
        family_name: String::new(),
        groups: Vec::new(),
        session_id: String::new(),
    }
}

#[derive(Debug, Deserialize)]
struct PluginFailurePayload {
    #[serde(rename = "userMessage")]
    user_message: Option<String>,
    #[serde(rename = "detailedMessage")]
    detailed_message: Option<String>,
}

fn execute<T: DeserializeOwned>(
    plugin_host: &PluginHostInstance,
    request: PluginEndpointRequest,
    fallback_message: &str,
) -> Result<T, String> {
    // Backend services use the registry loaded during startup. They must not
    // trigger plugin discovery as a side effect of an import/export operation.
    match plugin_host.handle_loaded_endpoint(request) {
        Ok(response) if (200..300).contains(&response.status) => {
            serde_json::from_slice(&response.body).map_err(|error| {
                format!("{fallback_message}: plugin returned an invalid success payload: {error}")
            })
        },
        Ok(response) => Err(format_plugin_failure(&response, fallback_message)),
        Err(error) => {
            let details = error.detailed_message.unwrap_or_default();
            if details.is_empty() {
                Err(error.user_message)
            } else {
                Err(format!("{}: {}", error.user_message, details))
            }
        }
    }
}

fn format_plugin_failure(response: &PluginEndpointResponse, fallback_message: &str) -> String {
    if let Ok(payload) = serde_json::from_slice::<PluginFailurePayload>(&response.body) {
        if let Some(message) = payload.user_message.filter(|value| !value.is_empty()) {
            return match payload.detailed_message.filter(|value| !value.is_empty()) {
                Some(details) => format!("{message}: {details}"),
                None => message,
            };
        }
    }

    let body = String::from_utf8_lossy(&response.body);
    if body.is_empty() {
        format!("{fallback_message} (HTTP status {})", response.status)
    } else {
        format!("{fallback_message} (HTTP status {}): {body}", response.status)
    }
}

/// Builds the application-facing dataset transfer service.
pub fn build_service_with_host(plugin_host: Arc<PluginHostInstance>) -> DatasetTransferService {
    DatasetTransferService::new(Arc::new(ProcessDatasetTransferAdapter { plugin_host }))
}
