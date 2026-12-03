//! Shared query parsing, validation and endpoint response helpers.
use super::*;

#[derive(Debug, Copy, Clone)]
pub(super) enum UriQueryKey {
    PId,
    FId,
    Table,
    Filter,
    Template,
    PFvId,
    CFvId,
    IncludeInactives,
}

impl std::fmt::Display for UriQueryKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value = match self {
            Self::PId => "PId",
            Self::FId => "FId",
            Self::Table => "Table",
            Self::Filter => "Filter",
            Self::Template => "Template",
            Self::PFvId => "PFvId",
            Self::CFvId => "CFvId",
            Self::IncludeInactives => "IncludeInactives",
        };
        formatter.write_str(value)
    }
}

#[derive(Debug, Copy, Clone)]
pub(super) enum UriExtensionQueryKey {
    FormId,
    FieldId,
    OptionNames,
    FormValueId,
}

impl std::fmt::Display for UriExtensionQueryKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value = match self {
            Self::FormId => "FormId",
            Self::FieldId => "FieldId",
            Self::OptionNames => "OptionNames",
            Self::FormValueId => "FormValueId",
        };
        formatter.write_str(value)
    }
}
pub(super) const DEFAULT_INCLUDE_INACTIVES: bool = false;

fn query_value(query: &str, key: &str) -> Option<String> {
    parse_form_urlencoded(query.as_bytes())
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.into_owned())
}

/// Parse a nested business-query wrapper. Only decode the wrapper again while
/// the expected field names are not visible; this keeps normal business values
/// (Base64, paths, option names) from being decoded an extra time.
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

/// Accept direct query parameters as declared in the manifest, while retaining
/// compatibility with legacy wrappers. The old parser discarded the outer
/// parameter name, so historical callers were not limited to `query=`.
pub(super) fn business_query(request: &PluginEndpointRequest) -> Option<String> {
    const BUSINESS_KEYS: &[&str] = &[
        "pid",
        "fid",
        "table",
        "filter",
        "template",
        "pfvid",
        "cfvid",
        "includeinactives",
        "formid",
        "fieldid",
        "optionnames",
        "formvalueid",
        "path",
        "data",
        "contractversion",
    ];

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
        } else if BUSINESS_KEYS.iter().any(|known| key.eq_ignore_ascii_case(known)) {
            direct_parameters.push((key.into_owned(), value.into_owned()));
        } else {
            legacy_wrapper_candidates.push((key.into_owned(), value.into_owned()));
        }
    }

    let inner_pairs = if let Some(wrapped_query) = wrapped_query {
        parse_wrapped_query(&wrapped_query, BUSINESS_KEYS)
    } else {
        let mut matched = None;
        for (index, (_, value)) in legacy_wrapper_candidates.iter().enumerate() {
            let candidate_pairs = parse_wrapped_query(value, BUSINESS_KEYS);
            if
                candidate_pairs
                    .iter()
                    .any(|(key, _)|
                        BUSINESS_KEYS.iter().any(|known| key.eq_ignore_ascii_case(known))
                    )
            {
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

    // A legacy wrapper may be combined with new direct parameters during the
    // transition. Merge both representations into one canonical query string.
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

pub(super) fn validate_dataset_transfer_version(query: &str) -> Result<(), PluginEndpointError> {
    let raw_version = optional_query(
        query,
        ProcessDatasetContracts::DatasetTransferContract::DATASET_TRANSFER_CONTRACT_VERSION_QUERY_PARAMETER
    );
    ProcessDatasetContracts::DatasetTransferContract::validate_dataset_transfer_contract_version(
        raw_version.as_deref()
    ).map_err(|error| {
        let code = match &error {
            ProcessDatasetContracts::DatasetTransferContract::DatasetTransferContractError::InvalidVersion(
                _,
            ) => {
                "invalid_dataset_transfer_contract_version"
            }
            ProcessDatasetContracts::DatasetTransferContract::DatasetTransferContractError::UnsupportedVersion {
                ..
            } => {
                "unsupported_dataset_transfer_contract_version"
            }
            _ => "invalid_dataset_transfer_contract_version",
        };
        PluginEndpointError::bad_request(
            code,
            "Dataset transfer contract version is not supported",
            error.to_string()
        )
    })
}

pub(super) fn required_query(
    query: &str,
    key: impl ToString,
    message: &str
) -> Result<String, PluginEndpointError> {
    query_value(query, &key.to_string()).ok_or_else(|| {
        PluginEndpointError::bad_request("missing_query_parameter", message, key.to_string())
    })
}

pub(super) fn optional_query(query: &str, key: impl ToString) -> Option<String> {
    query_value(query, &key.to_string())
}

pub(super) fn required_bool(
    query: &str,
    key: impl ToString,
    missing: &str,
    invalid: &str
) -> Result<bool, PluginEndpointError> {
    let value = required_query(query, key, missing)?;
    parse_query_bool(&value, "invalid_query_parameter", invalid)
}

pub(super) fn parse_query_bool(
    value: &str,
    code: &str,
    message: &str
) -> Result<bool, PluginEndpointError> {
    if value.eq_ignore_ascii_case("true") {
        Ok(true)
    } else if value.eq_ignore_ascii_case("false") {
        Ok(false)
    } else {
        Err(PluginEndpointError::bad_request(code, message, value.to_owned()))
    }
}

pub(super) fn optional_bool(
    query: &str,
    key: impl ToString,
    default: bool,
    invalid: &str
) -> Result<bool, PluginEndpointError> {
    let value = optional_query(query, key).unwrap_or_else(|| default.to_string());
    parse_query_bool(&value, "invalid_query_parameter", invalid)
}

pub(super) fn validate_patient_table(query: &str) -> Result<(), PluginEndpointError> {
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

pub(super) fn missing_query_error() -> PluginEndpointError {
    PluginEndpointError::bad_request(
        "missing_query_parameter",
        "Required endpoint query parameters are missing",
        "Provide the endpoint parameters directly; the legacy query=<parameters> wrapper is also accepted"
    )
}

pub(super) fn operation_error(message: &str, details: impl Into<String>) -> PluginEndpointError {
    PluginEndpointError::internal("process_tracker_operation_failed", message, details)
}

pub(super) fn json_result<T: serde::Serialize>(
    value: Result<T, PluginEndpointError>
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    PluginEndpointResponse::json(200, &value?)
}

#[cfg(test)]
mod dataset_transfer_version_tests {
    use super::validate_dataset_transfer_version;

    #[test]
    fn omitted_and_current_contract_versions_are_accepted() {
        assert!(validate_dataset_transfer_version("").is_ok());
        assert!(validate_dataset_transfer_version("contractVersion=1").is_ok());
        assert!(validate_dataset_transfer_version("CONTRACTVERSION=1").is_ok());
    }

    #[test]
    fn unsupported_contract_version_is_a_bad_request() {
        let error = validate_dataset_transfer_version("contractVersion=2").expect_err(
            "future versions must not be interpreted as version 1"
        );
        assert_eq!(error.status, 400);
        assert_eq!(error.code, "unsupported_dataset_transfer_contract_version");
    }

    #[test]
    fn malformed_contract_version_is_a_bad_request() {
        let error = validate_dataset_transfer_version("contractVersion=next").expect_err(
            "malformed versions must be rejected"
        );
        assert_eq!(error.status, 400);
        assert_eq!(error.code, "invalid_dataset_transfer_contract_version");
    }
}
