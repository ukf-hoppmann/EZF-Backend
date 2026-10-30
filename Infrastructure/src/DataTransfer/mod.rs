//! Concrete infrastructure adapter for dataset import/export through PluginHost.

use PluginContracts::ApiContract::{
    PluginEndpointRequest,
    PluginEndpointResponse,
    PluginHttpMethod,
    PluginPrincipal,
};
use base64::Engine;
use serde::Deserialize;
use serde_json::Value;
use std::{ path::Path, sync::Arc };
use PluginHost::PluginHostInstance::PluginHostInstance;
use UseCases::DataTransfer::Application::service::{ DatasetTransferPort, DatasetTransferService };

struct PluginDatasetTransfer {
    plugin_host: Arc<PluginHostInstance>,
}

impl DatasetTransferPort for PluginDatasetTransfer {
    fn import_dataset(&self, user_id: &str, data: &Value, template: bool) -> Result<(), String> {
        let payload = base64::engine::general_purpose::STANDARD.encode(data.to_string());
        let inner_query = format!("data={}&template={}", urlencoding::encode(&payload), template);
        let request = PluginEndpointRequest {
            endpoint_id: "import-dataset".to_owned(),
            method: PluginHttpMethod::Post,
            raw_path: "/importDataset".to_owned(),
            base_path: "/".to_owned(),
            raw_query: Some(format!("query={}", urlencoding::encode(&inner_query))),
            content_type: None,
            body: Vec::new(),
            principal: principal(user_id),
        };

        execute(&self.plugin_host, request, "Dataset import failed")
    }

    fn export_dataset(&self, user_id: &str, path: &Path, template: bool) -> Result<(), String> {
        let path_value = path.to_string_lossy();
        let inner_query = format!(
            "path={}&template={}",
            urlencoding::encode(path_value.as_ref()),
            template
        );
        let request = PluginEndpointRequest {
            endpoint_id: "export-dataset".to_owned(),
            method: PluginHttpMethod::Post,
            raw_path: "/exportDataset".to_owned(),
            base_path: "/".to_owned(),
            raw_query: Some(format!("query={}", urlencoding::encode(&inner_query))),
            content_type: None,
            body: Vec::new(),
            principal: principal(user_id),
        };

        execute(&self.plugin_host, request, "Dataset export failed")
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

fn execute(
    plugin_host: &PluginHostInstance,
    request: PluginEndpointRequest,
    fallback_message: &str
) -> Result<(), String> {
    match plugin_host.handle_endpoint(request) {
        Ok(response) if (200..300).contains(&response.status) => Ok(()),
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
    DatasetTransferService::new(Arc::new(PluginDatasetTransfer { plugin_host }))
}

/// Compatibility builder for older callers. BackendSrv uses `build_service_with_host`.
#[deprecated(note = "inject Arc<PluginHostInstance> using build_service_with_host")]
pub fn build_service() -> DatasetTransferService {
    #[allow(deprecated)]
    let plugin_host = PluginHost::Factory::shared_instance();
    build_service_with_host(plugin_host)
}
