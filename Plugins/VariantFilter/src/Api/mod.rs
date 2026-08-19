//! REST endpoint manifest and framework-neutral handlers for VariantFilter.

use Entities::{
    Data::{
        Error::ErrorData,
        Result::ResultData,
        SnvLoad::{ GetSnvCacheRequest, LoadSnvDataRequest, SnvCacheResponse, SnvLoadResponse },
    },
    Interfaces::KindOfRepoType,
};
use UseCases::{
    Interfaces::{ IPlugin::IPlugin, IResponse::IResponse },
    Plugin::ApiContract::{
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginKind,
        PluginManifest,
        get,
        post,
    },
    Protocol::VariantFilterFuncton,
};
use serde::{ Deserialize, Serialize, de::DeserializeOwned };
use serde_json::{ json, Value };
use std::collections::HashSet;
use uuid::Uuid;
use crate::VariantFilter;

const TITLE: &'static str = "Variant filtering";

#[derive(Debug, Deserialize)]
struct LoadRequest {
    patient_ids: Vec<Uuid>,
}

fn load_snv_data_request_example() -> Value {
    json!({
        "patient_ids": [
            "00000000-0000-0000-0000-000000000001",
            "00000000-0000-0000-0000-000000000002"
        ]
    })
}

pub(crate) fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "VariantFilter",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain
    );
    manifest.functions = [
        VariantFilterFuncton::LoadSnvData.to_string(),
        VariantFilterFuncton::GetSnvCache.to_string(),
    ]
        .into_iter()
        .map(|function| function.to_string())
        .collect();

    manifest.endpoints = vec![
        get(
            TITLE,
            "get-snv-cache",
            "/getSnvCache",
            "Returns SNV data cached for the current session",
            None,
            false
        ),
        post(
            TITLE,
            "load-snv-data",
            "/loadSnvData",
            "Loads SNV data into the session-related plugin cache",
            None
        )
            .request_body_description(
                "One or more unique patient UUIDs whose SNV data should be loaded into the current session cache"
            )
            .request_body_example(load_snv_data_request_example())
    ];

    manifest
}

pub(crate) fn handle(
    plugin: &mut VariantFilter,
    request: PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "load-snv-data" => load_snv_data(plugin, &request),
        "get-snv-cache" => get_snv_cache(plugin, &request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}

fn load_snv_data(
    plugin: &mut VariantFilter,
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let input: LoadRequest = serde_json
        ::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_snv_request",
                "The SNV load request is invalid",
                error.to_string()
            )
        })?;

    if input.patient_ids.is_empty() {
        return Err(
            PluginEndpointError::bad_request(
                "missing_patient_ids",
                "At least one patient ID is required",
                "patient_ids must not be empty"
            )
        );
    }

    let mut unique = HashSet::with_capacity(input.patient_ids.len());
    if input.patient_ids.iter().any(|patient_id| !unique.insert(*patient_id)) {
        return Err(
            PluginEndpointError::bad_request(
                "duplicate_patient_ids",
                "Patient IDs must not contain duplicates",
                "patient_ids contains at least one duplicate UUID"
            )
        );
    }

    let response: SnvLoadResponse = call_variant_filter(
        plugin,
        &request.principal.user_id,
        VariantFilterFuncton::LoadSnvData,
        &(LoadSnvDataRequest {
            session_key: request.principal.session_id.clone(),
            user_id: request.principal.user_id.clone(),
            patient_ids: input.patient_ids,
        })
    ).map_err(plugin_operation_error)?;

    PluginEndpointResponse::json(200, &response)
}

fn get_snv_cache(
    plugin: &mut VariantFilter,
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let cache: Option<SnvCacheResponse> = call_variant_filter(
        plugin,
        &request.principal.user_id,
        VariantFilterFuncton::GetSnvCache,
        &(GetSnvCacheRequest {
            session_key: request.principal.session_id.clone(),
            user_id: request.principal.user_id.clone(),
        })
    ).map_err(plugin_operation_error)?;

    match cache {
        Some(cache) => PluginEndpointResponse::json(200, &cache),
        None =>
            Err(
                PluginEndpointError::not_found(
                    "snv_cache_not_found",
                    "No SNV cache exists for the current session",
                    "No cache entry is associated with the authenticated session"
                )
            ),
    }
}

fn call_variant_filter<T, R>(
    plugin: &mut VariantFilter,
    user_id: &str,
    function: VariantFilterFuncton,
    request: &T
)
    -> Result<R, ErrorData>
    where T: Serialize + ?Sized, R: DeserializeOwned
{
    let function_name = function.to_string();
    let params = serde_json
        ::to_string(request)
        .map_err(|error| {
            error_data("VariantFilter request could not be created", error.to_string())
        })?;
    let protocol = plugin.buildProtocol(&function_name, &params);
    plugin.domainSetup(None, &protocol);
    let response = plugin
        .getDomain()
        .apply(user_id)
        .map_err(|error| { error_data("VariantFilter operation failed", error.to_string()) })?;
    let payload = result_payload(response)?;
    serde_json
        ::from_str::<R>(&payload)
        .map_err(|error| {
            error_data("VariantFilter result has an unexpected format", error.to_string())
        })
}

fn result_payload(response: Box<dyn IResponse>) -> Result<String, ErrorData> {
    if !response.hasRepository() {
        return Err(
            error_data("VariantFilter returned no result", "plugin response has no repository")
        );
    }

    let repository = response.getRepository();
    let encoded = repository
        .to_json(true)
        .map_err(|error| {
            error_data("VariantFilter result could not be read", error.to_string())
        })?;

    if repository.getType() == KindOfRepoType::ERRORREPO {
        return Err(
            serde_json
                ::from_str::<ErrorData>(&encoded)
                .unwrap_or_else(|error| {
                    error_data(
                        "VariantFilter returned an invalid error response",
                        error.to_string()
                    )
                })
        );
    }

    serde_json
        ::from_str::<ResultData>(&encoded)
        .map(|result| result.result)
        .map_err(|error|
            error_data("VariantFilter returned an invalid result response", error.to_string())
        )
}

fn error_data(message: &str, details: impl Into<String>) -> ErrorData {
    ErrorData {
        userMessage: message.to_owned(),
        detailedMessage: Some(details.into()),
    }
}

fn plugin_operation_error(error: ErrorData) -> PluginEndpointError {
    PluginEndpointError::internal(
        "variant_filter_operation_failed",
        error.userMessage,
        error.detailedMessage.unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_exports_only_the_public_snv_routes_and_functions() {
        let manifest = manifest();

        assert_eq!(manifest.functions, vec!["LoadSnvData".to_owned(), "GetSnvCache".to_owned()]);
        assert_eq!(manifest.endpoints.len(), 2);
        let load_endpoint = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/loadSnvData")
            .expect("load endpoint is missing");
        assert!(manifest.endpoints.iter().any(|endpoint| endpoint.path == "/getSnvCache"));

        let request_body = load_endpoint.request_body.as_ref().expect("request body is missing");
        let example = request_body.example.as_ref().expect("request example is missing");
        let parsed: LoadRequest = serde_json
            ::from_value(example.clone())
            .expect("request example does not match LoadRequest");
        assert_eq!(parsed.patient_ids.len(), 2);
        assert!(
            manifest.endpoints
                .iter()
                .all(|endpoint| !endpoint.id.to_ascii_lowercase().contains("clear"))
        );
    }
}
