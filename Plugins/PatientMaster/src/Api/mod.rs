/// HTTP-framework-neutral endpoint dispatcher for the PatientMaster domain plugin.
///
/// This module owns the public patient master-data endpoint contract, including patient list,
/// row-count, and persistence operations.
///
/// The module exposes a plugin manifest with endpoint definitions and routes incoming
/// requests to the appropriate patient use case. It validates endpoint input and maps application
/// and database failures into the framework-neutral plugin endpoint error contract.
///
/// # Public Functions
///
/// - `manifest()` - Returns the plugin manifest with endpoint definitions
/// - `handle()` - Routes incoming endpoint requests to the appropriate handler function
///
/// # Private Functions
///
/// - `get_patient_list()` - Returns patient records and identifiers
/// - `get_patient_row_count()` - Returns the filtered patient count
/// - `persist_patient()` - Persists a patient through the PatientMaster adapter
use FilterContracts::FilterRoot;
use base64::{ Engine, engine::general_purpose };
use form_urlencoded::parse as parse_form_urlencoded;
use PluginContracts::ApiContract::{
    PluginEndpointError,
    PluginEndpointRequest,
    PluginEndpointResponse,
    PluginKind,
    PluginManifest,
    post,
};
use serde::{ Deserialize, Serialize };
use serde_json::{ json, Value };
use uuid::Uuid;

use crate::{
    Adapters::{
        Reading::{
            Molgen::MolgenPatientSource,
            MolgenPatientRowCount::MolgenPatientRowCountSource,
        },
        Writing::MolgenPatientPersistence::MolgenPatientPersistence,
    },
    Application::{
        patient_list::{ GetPatientListError, GetPatientListRequest, get_patient_list_with },
        patient_row_count::{ GetPatientRowCountRequest, get_patient_row_count_with },
        persist_patient::{ PersistPatientRequest, persist_patient_with },
    },
    Entities::{ PatientWrapper::WrapupPatient },
};

const TITLE: &str = "Working patient master data";

#[derive(Debug, Copy, Clone)]
enum UriQueryKey {
    Table,
    Filter,
}

impl std::fmt::Display for UriQueryKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value = match self {
            Self::Table => "Table",
            Self::Filter => "Filter",
        };
        formatter.write_str(value)
    }
}

#[derive(Default, Debug, Deserialize, Serialize)]
struct LoadRequest {
    patient_ids: Vec<Uuid>,
}

fn load_patient_data_request_example() -> Value {
    json!(LoadRequest {
        patient_ids: vec![
            Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap(),
            Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap()
        ],
    })
}

fn missing_query_error() -> PluginEndpointError {
    PluginEndpointError::bad_request(
        "missing_query_parameter",
        "The query parameter is required",
        "Provide the endpoint query using query=<parameters>"
    )
}

fn query_value(query: &str, key: &str) -> Option<String> {
    parse_form_urlencoded(query.as_bytes())
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.into_owned())
}

fn business_query(request: &PluginEndpointRequest) -> Option<String> {
    let raw = match request.raw_query.as_deref()?.split_once('=') {
        Some((_, value)) => value.to_string(),
        _ => request.raw_query.as_deref()?.to_string(),
    };

    let decoded_query = urlencoding::decode(&raw).ok()?.to_string();
    query_value(&decoded_query, "query").or_else(|| Some(decoded_query))
}

fn required_query(
    query: &str,
    key: impl ToString,
    message: &str
) -> Result<String, PluginEndpointError> {
    let decoded_query = urlencoding
        ::decode(query)
        .map_err(|error| {
            PluginEndpointError::bad_request("invalid_query_parameter", message, error.to_string())
        })?
        .to_string();

    query_value(&decoded_query, &key.to_string().to_lowercase()).ok_or_else(|| {
        PluginEndpointError::bad_request("missing_query_parameter", message, key.to_string())
    })
}

fn optional_query(query: &str, key: impl ToString) -> Option<String> {
    let decoded_query = urlencoding::decode(query).ok()?.to_string();
    query_value(&decoded_query, &key.to_string().to_lowercase())
}

fn validate_patient_table(query: &str) -> Result<(), PluginEndpointError> {
    let table = required_query(
        query,
        UriQueryKey::Table,
        "Table name is missing for this operation"
    )?;
    if table.eq_ignore_ascii_case("PATIENTS") {
        return Ok(());
    }

    Err(
        PluginEndpointError::bad_request(
            "unsupported_table",
            "'patients' table only is supported for this operation",
            table
        )
    )
}

pub(crate) fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "PatientMaster",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain
    ).with_description(
        "Provides access to patient master data, including patient records and patient-list queries."
    );

    manifest.endpoints = vec![
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-table-row-count", "/getTableRowCount")
            .documented(
                TITLE,
                "Returns the number of rows in the patient table",
                Some("Query: table={tablename}&filter={expression}")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("table")
                    .documented("Table name")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("filter")
                    .documented("Base64 encoded filter JSON")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-patient-list", "/getPatientList")
            .documented(
                TITLE,
                "Returns a list of all patients in the system",
                Some("Query: table={tablename}&filter={expression}")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("table")
                    .documented("Table name")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("filter")
                    .documented("Base64 encoded filter JSON")
            ),
        post(
            TITLE,
            "persist-patient",
            "/persistPatient",
            "Persists patient data into the system",
            None
        )
            .request_body_description(
                "A typed LoadRequest payload containing the patient IDs to be persisted"
            )
            .request_body_example(load_patient_data_request_example())
    ];

    manifest
}

pub(crate) fn handle(
    request: PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-table-row-count" => get_patient_row_count(&request),
        "get-patient-list" => get_patient_list(&request),
        "persist-patient" => persist_patient(&request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}

fn get_patient_row_count(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(missing_query_error());
    };

    validate_patient_table(&query)?;
    let filter = optional_query(&query, UriQueryKey::Filter)
        .map(|encoded| {
            let decoded = general_purpose::STANDARD
                .decode(&encoded)
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_filter",
                        "Filter must be Base64-encoded JSON",
                        error.to_string()
                    )
                })?;
            let filter_root = serde_json
                ::from_slice::<FilterContracts::FilterRoot>(&decoded)
                .map_err(|error| {
                    let message = if error.is_data() {
                        "Filter JSON has an invalid structure"
                    } else {
                        "Filter must contain valid JSON"
                    };
                    PluginEndpointError::bad_request("invalid_filter", message, error.to_string())
                })?;
            Ok::<FilterRoot, PluginEndpointError>(filter_root)
        })
        .transpose()?;

    let filter = filter.unwrap_or_default();
    let result = get_patient_row_count_with(
        &MolgenPatientRowCountSource,
        &request.principal.user_id,
        &(GetPatientRowCountRequest { filter })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "patient_row_count_failed",
            "Failed to load the patient row count",
            error.to_string()
        )
    })?;
    PluginEndpointResponse::json(200, &result)
}

fn get_patient_list(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(missing_query_error());
    };

    validate_patient_table(&query)?;
    let filter = optional_query(&query, UriQueryKey::Filter)
        .map(|encoded| {
            let decoded = general_purpose::STANDARD
                .decode(&encoded)
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_filter",
                        "Filter must be Base64-encoded JSON",
                        error.to_string()
                    )
                })?;
            let filter_root = serde_json
                ::from_slice::<FilterContracts::FilterRoot>(&decoded)
                .map_err(|error| {
                    let message = if error.is_data() {
                        "Filter JSON has an invalid structure"
                    } else {
                        "Filter must contain valid JSON"
                    };
                    PluginEndpointError::bad_request("invalid_filter", message, error.to_string())
                })?;
            Ok::<FilterRoot, PluginEndpointError>(filter_root)
        })
        .transpose()?;

    let filter = filter.unwrap_or_default();
    let result = get_patient_list_with(
        &MolgenPatientSource,
        &request.principal.user_id,
        &(GetPatientListRequest { filter })
    ).map_err(|error| {
        match error {
            GetPatientListError::Source(details) =>
                PluginEndpointError::internal(
                    "patient_list_failed",
                    "Failed to load the patient list",
                    details
                ),
        }
    })?;
    PluginEndpointResponse::json(200, &result)
}

fn persist_patient(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let patient: WrapupPatient = serde_json
        ::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_patient",
                "The patient data is invalid",
                error.to_string()
            )
        })?;

    persist_patient_with(
        &MolgenPatientPersistence,
        &request.principal.username,
        &(PersistPatientRequest {
            is_new: patient.isNew,
            patient: patient.patient,
        })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "patient_persistence_failed",
            "Failed to persist patient data",
            error.to_string()
        )
    })?;

    Ok(PluginEndpointResponse::no_content())
}

#[cfg(test)]
mod response_contract_tests {
    use super::*;
    use PluginContracts::ApiContract::{ PluginHttpMethod, PluginPrincipal };

    fn request_without_query() -> PluginEndpointRequest {
        PluginEndpointRequest {
            endpoint_id: "get-table-row-count".to_owned(),
            method: PluginHttpMethod::Get,
            raw_path: "/getTableRowCount".to_owned(),
            base_path: String::new(),
            raw_query: None,
            content_type: None,
            body: Vec::new(),
            principal: PluginPrincipal {
                user_id: "user-1".to_owned(),
                username: "user-1".to_owned(),
                given_name: String::new(),
                family_name: String::new(),
                groups: Vec::new(),
                session_id: "session-1".to_owned(),
            },
        }
    }

    #[test]
    fn missing_query_is_a_bad_request_not_a_200_null_response() {
        let error = handle(request_without_query()).expect_err("query is required");
        assert_eq!(error.status, 400);
        assert_eq!(error.code, "missing_query_parameter");
    }
}
