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
use serde_json::{ json, Value };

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
    Entities::{
        PatientCore::{ PatientCore, Sex },
        PatientWrapper::WrapupPatient,
    },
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

fn persist_patient_request_example() -> Value {
    json!(WrapupPatient {
        isNew: true,
        patient: PatientCore {
            id: Some("00000000-0000-0000-0000-000000000001".to_owned()),
            first_name: "Ada".to_owned(),
            last_name: "Example".to_owned(),
            primary_hospital_id: "hospital-id".to_owned(),
            date_of_birth: json!("1980-01-01"),
            sex: Sex::Female,
            identifiers: None,
        },
    })
}

fn missing_query_error() -> PluginEndpointError {
    PluginEndpointError::bad_request(
        "missing_query_parameter",
        "Required endpoint query parameters are missing",
        "Provide direct endpoint parameters such as table=PATIENTS; the legacy query=<parameters> wrapper is also accepted"
    )
}

fn query_value(query: &str, key: &str) -> Option<String> {
    parse_form_urlencoded(query.as_bytes())
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.into_owned())
}

/// Parses a nested business-query wrapper. The outer HTTP query has already
/// been decoded once by `form_urlencoded`; older clients may have encoded the
/// inner separators one additional time. Only decode the wrapper while the
/// expected business key is still not visible, so ordinary values (including
/// Base64 and paths) are not decoded an extra time.
fn parse_wrapped_query(value: &str, expected_keys: &[&str]) -> Vec<(String, String)> {
    let mut candidate = value.to_owned();
    for _ in 0..=2 {
        let pairs: Vec<(String, String)> = parse_form_urlencoded(candidate.as_bytes())
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        let contains_expected_key = pairs
            .iter()
            .any(|(key, _)|
                expected_keys.iter().any(|expected| key.eq_ignore_ascii_case(expected))
            );
        let lower_candidate = candidate.to_ascii_lowercase();
        let may_have_encoded_structure =
            lower_candidate.contains("%3d") || lower_candidate.contains("%25");
        if contains_expected_key || !may_have_encoded_structure {
            return pairs;
        }

        let Ok(decoded) = urlencoding::decode(&candidate) else {
            return pairs;
        };
        let decoded = decoded.into_owned();
        if decoded == candidate {
            return pairs;
        }
        candidate = decoded;
    }

    parse_form_urlencoded(candidate.as_bytes())
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}

/// Normalizes the query string used by this plugin's business handlers.
///
/// The public contract exposes business fields directly (for example
/// `?table=PATIENTS&filter=...`). Older callers may wrap those fields in a
/// parameter such as `query=...`. The original parser did not constrain the
/// wrapper's outer name, so retain that behavior for legacy callers while
/// preferring the documented `query` name.
fn business_query(request: &PluginEndpointRequest) -> Option<String> {
    let raw_query = request.raw_query.as_deref()?;
    let mut wrapped_query = None;
    let mut direct_parameters = Vec::new();
    let mut legacy_wrapper_candidates = Vec::new();

    for (key, value) in parse_form_urlencoded(raw_query.as_bytes()) {
        if key.eq_ignore_ascii_case("query") {
            if wrapped_query.is_some() {
                return None;
            }
            wrapped_query = Some(value.into_owned());
        } else if key.eq_ignore_ascii_case("table") || key.eq_ignore_ascii_case("filter") {
            direct_parameters.push((key.into_owned(), value.into_owned()));
        } else {
            // The pre-refactor parser accepted any outer key because it
            // discarded the key before parsing its value. Preserve that
            // compatibility only when the value actually contains a known
            // business-query field.
            legacy_wrapper_candidates.push((key.into_owned(), value.into_owned()));
        }
    }

    let inner_pairs = if let Some(wrapped_query) = wrapped_query {
        parse_wrapped_query(&wrapped_query, &["table"])
    } else {
        let direct_has_table = direct_parameters
            .iter()
            .any(|(key, _)| key.eq_ignore_ascii_case("table"));
        if direct_has_table {
            return Some(raw_query.to_owned());
        }

        let mut matched = None;
        for (index, (_, value)) in legacy_wrapper_candidates.iter().enumerate() {
            let candidate_pairs = parse_wrapped_query(value, &["table"]);
            if candidate_pairs.iter().any(|(key, _)| key.eq_ignore_ascii_case("table")) {
                matched = Some((index, candidate_pairs));
                break;
            }
        }
        let Some((index, pairs)) = matched else {
            return Some(raw_query.to_owned());
        };
        legacy_wrapper_candidates.remove(index);
        pairs
    };

    // During migration, callers may combine the legacy wrapper with direct
    // parameters. Preserve them and serialize one canonical query string.
    direct_parameters.extend(legacy_wrapper_candidates);
    let mut serializer = form_urlencoded::Serializer::new(String::new());
    for (key, value) in inner_pairs {
        serializer.append_pair(&key, &value);
    }
    for (key, value) in direct_parameters {
        serializer.append_pair(&key, &value);
    }

    Some(serializer.finish())
}

fn optional_query(query: &str, key: impl ToString) -> Option<String> {
    query_value(query, &key.to_string())
}

fn validate_patient_table(query: &str) -> Result<(), PluginEndpointError> {
    let Some(table) = optional_query(query, UriQueryKey::Table) else {
        let received_keys = parse_form_urlencoded(query.as_bytes())
            .map(|(key, _)| key.into_owned())
            .collect::<Vec<_>>();
        let diagnostic = format!("received query parameter names: [{}]", received_keys.join(", "));
        return Err(
            PluginEndpointError::bad_request(
                "missing_query_parameter",
                format!("Table name is missing for this operation ({diagnostic})"),
                "Provide the required table=PATIENTS parameter"
            )
        );
    };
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
            .authenticated_only()
            .documented(
                TITLE,
                "Returns the number of rows in the patient table",
                Some("Query: table=PATIENTS[&filter={Base64 encoded filter JSON}]")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("table")
                    .documented("Table name")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("filter")
                    .documented("Base64 encoded filter JSON; omitted means an empty filter")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-patient-list", "/getPatientList")
            .authenticated_only()
            .documented(
                TITLE,
                "Returns a list of all patients in the system",
                Some("Query: table=PATIENTS[&filter={Base64 encoded filter JSON}]")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("table")
                    .documented("Table name")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("filter")
                    .documented("Base64 encoded filter JSON; omitted means an empty filter")
            ),
        post(
            TITLE,
            "persist-patient",
            "/persistPatient",
            "Persists patient data into the system",
            None
        )
            .authenticated_only()
            .request_body_description(
                "A WrapupPatient payload containing the is_new flag and the patient_core object"
            )
            .request_body_example(persist_patient_request_example())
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

    fn required_query(
        query: &str,
        key: impl ToString,
        message: &str
    ) -> Result<String, PluginEndpointError> {
        query_value(query, &key.to_string()).ok_or_else(|| {
            PluginEndpointError::bad_request("missing_query_parameter", message, key.to_string())
        })
    }

    fn request_without_query() -> PluginEndpointRequest {
        PluginEndpointRequest {
            request_id: None,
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

    fn request_with_query(raw_query: &str) -> PluginEndpointRequest {
        let mut request = request_without_query();
        request.raw_query = Some(raw_query.to_owned());
        request
    }

    #[test]
    fn manifest_declares_authenticated_only_for_all_patient_master_endpoints() {
        let manifest = manifest();
        assert_eq!(manifest.endpoints.len(), 3);
        assert!(
            manifest.endpoints.iter().all(|endpoint|
                endpoint.authorization ==
                    PluginContracts::ApiContract::PluginEndpointAuthorization::AuthenticatedOnly
            )
        );
    }

    #[test]
    fn persist_patient_manifest_example_matches_the_handler_request_type() {
        let manifest = manifest();
        let endpoint = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/persistPatient")
            .expect("persistPatient endpoint must be declared");
        let example = endpoint.request_body
            .as_ref()
            .and_then(|body| body.example.clone())
            .expect("persistPatient request body example must be declared");

        let parsed: WrapupPatient = serde_json::from_value(example.clone())
            .expect("manifest example must deserialize as WrapupPatient");
        assert!(parsed.isNew);
        assert_eq!(parsed.patient.id.as_deref(), Some("00000000-0000-0000-0000-000000000001"));
        assert_eq!(parsed.patient.first_name, "Ada");
        assert_eq!(parsed.patient.last_name, "Example");
        assert_eq!(parsed.patient.primary_hospital_id, "hospital-id");
        assert_eq!(parsed.patient.date_of_birth, json!("1980-01-01"));
        assert_eq!(parsed.patient.sex, Sex::Female);
        assert_eq!(example["is_new"], true);
        assert!(example.get("patient_ids").is_none());
    }

    #[test]
    fn missing_query_is_a_bad_request_not_a_200_null_response() {
        let error = handle(request_without_query()).expect_err("query is required");
        assert_eq!(error.status, 400);
        assert_eq!(error.code, "missing_query_parameter");
    }

    #[test]
    fn missing_table_diagnostic_reports_parameter_names_without_values() {
        let query = business_query(&request_with_query("parameters=not-a-business-query")).expect(
            "raw query should be retained for a useful validation error"
        );
        let error = validate_patient_table(&query).expect_err("table parameter is missing");
        assert_eq!(error.code, "missing_query_parameter");
        assert!(error.user_message.contains("parameters"));
        assert!(!error.user_message.contains("not-a-business-query"));
    }

    #[test]
    fn direct_query_parameters_match_the_manifest_contract() {
        let query = business_query(
            &request_with_query("table=PATIENTS&filter=eyJ4IjoxfQ%3D%3D")
        ).expect("direct parameters should be accepted");
        assert_eq!(
            required_query(&query, UriQueryKey::Table, "table is required").unwrap(),
            "PATIENTS"
        );
        assert_eq!(optional_query(&query, UriQueryKey::Filter).as_deref(), Some("eyJ4IjoxfQ=="));
    }

    #[test]
    fn legacy_wrapped_query_remains_compatible_without_double_decoding_values() {
        let query = business_query(
            &request_with_query("query=table%3DPATIENTS%26filter%3Dabc%252B123")
        ).expect("legacy query wrapper should remain accepted");
        assert_eq!(
            required_query(&query, UriQueryKey::Table, "table is required").unwrap(),
            "PATIENTS"
        );
        assert_eq!(optional_query(&query, UriQueryKey::Filter).as_deref(), Some("abc+123"));
    }

    #[test]
    fn legacy_wrapper_keeps_compatibility_with_non_query_outer_parameter_names() {
        for raw_query in [
            "parameters=table%3DPATIENTS%26filter%3Dabc%252B123",
            "testparams=table%3DPATIENTS%26filter%3Dabc%252B123",
            "parameters=table=PATIENTS&filter=abc%2B123",
        ] {
            let query = business_query(&request_with_query(raw_query)).expect(
                "legacy outer wrapper name should be accepted"
            );
            assert_eq!(
                required_query(&query, UriQueryKey::Table, "table is required").unwrap(),
                "PATIENTS"
            );
            assert_eq!(optional_query(&query, UriQueryKey::Filter).as_deref(), Some("abc+123"));
        }
    }

    #[test]
    fn unknown_wrapper_and_direct_parameters_are_merged() {
        let query = business_query(
            &request_with_query("parameters=table%3DPATIENTS&filter=abc%2B123")
        ).expect("legacy wrapper and direct parameters should be accepted");
        assert_eq!(
            required_query(&query, UriQueryKey::Table, "table is required").unwrap(),
            "PATIENTS"
        );
        assert_eq!(optional_query(&query, UriQueryKey::Filter).as_deref(), Some("abc+123"));
    }

    #[test]
    fn double_encoded_legacy_wrapper_remains_compatible_without_changing_values() {
        let query = business_query(
            &request_with_query("query=table%253DPATIENTS%2526filter%253Dabc%25252B123")
        ).expect("double-encoded legacy query wrapper should be accepted");
        assert_eq!(
            required_query(&query, UriQueryKey::Table, "table is required").unwrap(),
            "PATIENTS"
        );
        assert_eq!(optional_query(&query, UriQueryKey::Filter).as_deref(), Some("abc+123"));
    }

    #[test]
    fn legacy_wrapper_and_direct_parameters_are_merged() {
        let query = business_query(
            &request_with_query("query=table%3DPATIENTS&filter=abc%2B123")
        ).expect("mixed legacy and direct parameters should be accepted");
        assert_eq!(
            required_query(&query, UriQueryKey::Table, "table is required").unwrap(),
            "PATIENTS"
        );
        assert_eq!(optional_query(&query, UriQueryKey::Filter).as_deref(), Some("abc+123"));
    }

    #[test]
    fn patient_query_contract_matches_the_handlers() {
        let manifest = manifest();
        assert_eq!(manifest.endpoints.len(), 3);
        for path in ["/getPatientList", "/getTableRowCount"] {
            let endpoint = manifest.endpoints
                .iter()
                .find(|endpoint| endpoint.path == path)
                .expect("patient read endpoint must be declared");
            let table = endpoint.query_parameters
                .iter()
                .find(|parameter| parameter.name == "table")
                .expect("table parameter must be declared");
            let filter = endpoint.query_parameters
                .iter()
                .find(|parameter| parameter.name == "filter")
                .expect("filter parameter must be declared");
            assert!(table.required, "table must be required for {path}");
            assert!(!filter.required, "filter must be optional for {path}");
            assert!(endpoint.query_parameters.iter().all(|parameter| parameter.name != "query"));
        }
    }
}
