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
use PluginContracts::ApiContract::{
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginKind,
        PluginManifest,
        get,
        post,
};
use crate::{
    Adapters::Reading::Molgen::MolgenSnvSource,
    Application::{
        cache::{ SnvCacheError, SnvCacheStore, current_cache_response, shared_snv_cache },
        filter_engine::{ FilterEngineError, run_filter },
        filtered_cache::{
            FilteredResultCacheStore,
            FilteredResultEntry,
            settings_fingerprint,
            shared_filtered_result_cache,
        },
        load::load_snvs_with,
    },
    Entities::{
        SnvFilter::{ FilterResultResponse, FilterSettings },
        SnvLoad::{ LoadSnvDataRequest, SnvCacheResponse },
    },
};
use serde::{ Deserialize, Serialize };
use serde_json::{ json, Value };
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
    manifest.functions = Vec::new();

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
    request: PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "load-snv-data" => load_snv_data(&request),
        "get-snv-cache" => get_snv_cache(&request),
        "filter-snv-data" => filter_snv_data(&request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}

fn load_snv_data(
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

    let load_request = LoadSnvDataRequest {
        session_key: request.principal.session_id.clone(),
        user_id: request.principal.user_id.clone(),
        patient_ids: input.patient_ids,
    };
    let response = load_snvs_with(
        &MolgenSnvSource,
        shared_snv_cache(),
        &load_request,
        &request.principal.user_id
    ).map_err(|error| {
        PluginEndpointError::internal(
            "variant_filter_load_failed",
            "The SNV data could not be loaded",
            error.to_string()
        )
    })?;

    PluginEndpointResponse::json(200, &response)
}

fn get_snv_cache(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let cache: Option<SnvCacheResponse> = current_cache_response(
        shared_snv_cache(),
        &request.principal.session_id,
        &request.principal.user_id
    ).map_err(|error| {
        PluginEndpointError::internal(
            "variant_filter_cache_failed",
            "The SNV cache could not be read",
            error.to_string()
        )
    })?;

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
/// Calls the application service directly, matching the other endpoint-local VariantFilter
/// services. No global protocol or user-function enum is involved.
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
        .map_err(filtered_cache_error)?;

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

fn filtered_cache_error(error: crate::Application::filtered_cache::FilteredCacheError) -> PluginEndpointError {
    use crate::Application::filtered_cache::FilteredCacheError;

    match error {
        FilteredCacheError::CapacityExceeded | FilteredCacheError::EntryTooLarge =>
            PluginEndpointError::new(
                503,
                "variant_filter_cache_capacity",
                "The filtered result cache is temporarily at capacity",
                Some(error.to_string())
            ),
        _ => PluginEndpointError::internal(
            "variant_filter_result_cache_failed",
            "The filtered result could not be cached",
            error.to_string()
        ),
    }
}

fn filter_engine_error(error: FilterEngineError) -> PluginEndpointError {
    PluginEndpointError::bad_request(
        "invalid_filter_request",
        "The filter request could not be evaluated",
        error.to_string()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_exports_only_the_public_snv_routes_and_functions() {
        let manifest = manifest();

        assert!(manifest.functions.is_empty());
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
