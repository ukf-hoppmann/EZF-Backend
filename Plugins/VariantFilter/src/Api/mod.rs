use Common::Helper::Functions::format_json_without_escape_sequences;
/// API module for the VariantFilter plugin.
///
/// This module handles the HTTP endpoints for variant filtering operations, including:
/// - Loading SNV (Single Nucleotide Variant) data into session cache
/// - Retrieving cached SNV data
/// - Filtering SNV data based on provided settings
///
/// The module exposes a plugin manifest with endpoint definitions and routes incoming
/// requests to the appropriate handler functions. It manages interaction with internal
/// caches (SNV cache and filtered result cache) and the filter engine, while providing
/// appropriate error handling and validation for all operations.
///
/// # Public Functions
///
/// - `manifest()` - Returns the plugin manifest with endpoint definitions and supported functions
/// - `handle()` - Routes incoming endpoint requests to the appropriate handler function
///
/// # Private Functions
///
/// - `load_snv_data()` - Loads SNV data for specified patients into session cache
/// - `get_snv_cache()` - Retrieves the current session's cached SNV data
/// - `filter_snv_data()` - Filters cached SNV data based on provided filter settings
/// - `cache_error()` - Converts cache errors to plugin endpoint errors
/// - `filter_engine_error()` - Converts filter engine errors to plugin endpoint errors
/// - `call_variant_filter()` - Invokes internal variant filter operations via the protocol layer
/// - `result_payload()` - Extracts and validates response payload from filter operations
/// - `error_data()` - Creates error data objects with user and detailed messages
/// - `plugin_operation_error()` - Converts internal operation errors to plugin endpoint errors
use Entities::{ Data::{ Error::ErrorData, Result::ResultData }, Interfaces::KindOfRepoType };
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
use crate::{
    Application::{
        cache::{ SnvCacheError, SnvCacheStore, shared_snv_cache },
        filter_engine::{ FilterEngineError, run_filter },
        filtered_cache::{
            FilteredResultCacheStore,
            FilteredResultEntry,
            settings_fingerprint,
            shared_filtered_result_cache,
        },
        snvloader::normalize_snv_payload,
    },
    Entities::{
        SnvFilter::{ FilterResultResponse, FilterSettings },
        SnvLoad::{ GetSnvCacheRequest, LoadSnvDataRequest, SnvCacheResponse, SnvLoadResponse },
    },
    VariantFilter,
};
use serde::{ Deserialize, Serialize, de::DeserializeOwned };
use serde_json::{ json, Value };
use std::any::Any;
use std::collections::HashSet;
use uuid::Uuid;

const TITLE: &str = "Variant filtering";

#[derive(Default, Debug, Deserialize, Serialize)]
struct LoadRequest {
    patient_ids: Vec<Uuid>,
}

fn load_snv_data_request_example() -> Value {
    json!(LoadRequest {
        patient_ids: vec![
            Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap(),
            Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap()
        ],
    })
}

fn filter_snv_data_request_example() -> Value {
    json!(FilterSettings::default())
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
            "filter-snv-data",
            "/filterSnvData",
            "Filters the SNV data cached for the current session",
            None
        )
            .request_body_description(
                "A typed FilterSettings payload (simple, complex, and custom filters) evaluated against the current session's SNV cache"
            )
            .request_body_example(filter_snv_data_request_example()),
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
        "filter-snv-data" => filter_snv_data(&request),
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

/// Filters the current session's cached SNV data. Unlike `load_snv_data`/`get_snv_cache`, this
/// calls straight into `Application::filter_engine` instead of going through the internal
/// Protocol/`IOperation` dispatch (`buildProtocol`/`domainSetup`/`getDomain().apply()`): that
/// detour is an implementation choice of the two older endpoints, not a requirement of the
/// dynamic REST contract (`handle_endpoint` only requires returning a `PluginEndpointResponse`),
/// so this endpoint stays entirely inside the plugin crate with no `Entities`/`UseCases` enum
/// additions.
fn filter_snv_data(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let settings: FilterSettings = serde_json
        ::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_filter_settings",
                "The filter settings are invalid",
                error.to_string()
            )
        })?;

    let cache_entry = shared_snv_cache()
        .current(&request.principal.session_id)
        .map_err(cache_error)?
        .ok_or_else(|| {
            PluginEndpointError::not_found(
                "snv_cache_not_found",
                "No SNV cache exists for the current session",
                "Load SNV data before filtering it"
            )
        })?;

    if cache_entry.user_id != request.principal.user_id {
        return Err(
            PluginEndpointError::internal(
                "snv_cache_owner_mismatch",
                "The SNV cache does not belong to the authenticated user",
                "session owner mismatch"
            )
        );
    }

    let result = run_filter(&cache_entry.dataset, &settings).map_err(filter_engine_error)?;

    let fingerprint = settings_fingerprint(&settings).unwrap_or_default();
    shared_filtered_result_cache()
        .publish(FilteredResultEntry {
            session_key: request.principal.session_id.clone(),
            user_id: request.principal.user_id.clone(),
            raw_load_generation: cache_entry.generation,
            settings_fingerprint: fingerprint,
            raw_data: result.raw_data.clone(),
            kept_variant_count: result.kept_variant_count,
            created_at: crate::Application::filtered_cache::now(),
        })
        .map_err(|error| {
            PluginEndpointError::internal(
                "variant_filter_result_cache_failed",
                "The filtered result could not be cached",
                error.to_string()
            )
        })?;

    let response = FilterResultResponse {
        kept_variant_count: result.kept_variant_count,
        raw_data: serde_json
            ::to_value(&result.raw_data)
            .map_err(|error| {
                PluginEndpointError::internal(
                    "variant_filter_response_serialization_failed",
                    "The filtered result could not be serialized",
                    error.to_string()
                )
            })?,
    };

    PluginEndpointResponse::json(200, &response)
}

fn cache_error(error: SnvCacheError) -> PluginEndpointError {
    PluginEndpointError::internal(
        "variant_filter_cache_failed",
        "The SNV cache could not be read",
        error.to_string()
    )
}

fn filter_engine_error(error: FilterEngineError) -> PluginEndpointError {
    PluginEndpointError::bad_request(
        "invalid_filter_request",
        "The filter request could not be evaluated",
        error.to_string()
    )
}

fn call_variant_filter_post_processing<T>(
    request: &T,
    response: &Box<dyn IResponse>
) -> Result<String, ErrorData>
    where T: Serialize + Any + Sized
{
    let kind_of_request = (request as &dyn Any).downcast_ref::<LoadSnvDataRequest>();

    let payload = if let Some(load_snv_request) = kind_of_request {
        let raw = result_payload(response)?;

        let read_result = format_json_without_escape_sequences(&raw).map_err(|error| {
            error_data("Conversion error", error.to_string())
        })?;

        let normalized_payload = normalize_snv_payload(&read_result).map_err(|error| {
            error_data("Migration error", error.to_string())
        })?;

        let started = std::time::Instant::now();
        let cache = shared_snv_cache();
        let ticket = cache
            .begin_load(
                &load_snv_request.session_key,
                &load_snv_request.user_id,
                load_snv_request.patient_ids.clone()
            )
            .map_err(|error| { error_data("Cache error", error.to_string()) })?;

        let command = crate::Entities::SnvLoad::SnvLoadCommand {
            ticket,
            raw_data: normalized_payload.raw_data,
            selections: normalized_payload.selections,
        };

        if command.selections.iter().any(|selection| selection.analysis_id.is_none()) {
            cache
                .abort_load(&command.ticket)
                .map_err(|error| { error_data("Cache error", error.to_string()) })?;
            let mut response = crate::Application::load::build_not_loaded_response(&command);
            response.duration_ms = crate::Application::load::elapsed_millis(started);
        }

        let selected_patients: Vec<_> = command.selections
            .iter()
            .map(|selection| selection.patient_id)
            .collect();
        if selected_patients != command.ticket.patient_ids {
            return Err(
                error_data(
                    "Selection mismatch",
                    crate::Application::load
                        ::abort_with_error(
                            cache,
                            &command.ticket,
                            crate::Application::load::SnvLoadError::SelectionMismatch
                        )
                        .to_string()
                )
            );
        }

        let ticket = command.ticket.clone();
        let mut response = match crate::Application::load::publish_loaded(cache, command) {
            Ok(response) => response,
            Err(error) => {
                return Err(
                    error_data(
                        "Selection mismatch",
                        crate::Application::load
                            ::abort_with_error(cache, &ticket, error)
                            .to_string()
                    )
                );
            }
        };

        response.duration_ms = crate::Application::load::elapsed_millis(started);

        serde_json
            ::to_string(&response)
            .map_err(|error| error_data("Migration error", error.to_string()))?
    } else {
        result_payload(response)?
    };

    Ok(payload)
}

fn call_variant_filter<T, R>(
    plugin: &mut VariantFilter,
    user_id: &str,
    function: VariantFilterFuncton,
    request: &T
)
    -> Result<R, ErrorData>
    where T: Serialize + Any + Sized, R: DeserializeOwned
{
    let function_name = function.to_string();
    let params = serde_json
        ::to_string(request)
        .map_err(|error| {
            error_data("VariantFilter request could not be created", error.to_string())
        })?;
    let protocol = plugin.buildProtocol(&function_name, &params);
    plugin.domainSetup(None, &protocol);

    let ref response = plugin
        .getDomain()
        .apply(user_id)
        .map_err(|error| { error_data("VariantFilter operation failed", error.to_string()) })?;

    serde_json
        ::from_str::<R>(&call_variant_filter_post_processing(request, response)?)
        .map_err(|error| {
            error_data("VariantFilter result has an unexpected format", error.to_string())
        })
}

fn result_payload(response: &Box<dyn IResponse>) -> Result<String, ErrorData> {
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
        assert_eq!(manifest.endpoints.len(), 3);
        let load_endpoint = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/loadSnvData")
            .expect("load endpoint is missing");
        assert!(manifest.endpoints.iter().any(|endpoint| endpoint.path == "/getSnvCache"));

        let filter_endpoint = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/filterSnvData")
            .expect("filter endpoint is missing");
        let filter_request_body = filter_endpoint.request_body
            .as_ref()
            .expect("filter request body is missing");
        let filter_example = filter_request_body.example
            .as_ref()
            .expect("filter request example is missing");
        let parsed_filter_settings: FilterSettings = serde_json
            ::from_value(filter_example.clone())
            .expect("filter request example does not match FilterSettings");
        assert_eq!(parsed_filter_settings.custom_filters.len(), 0);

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
