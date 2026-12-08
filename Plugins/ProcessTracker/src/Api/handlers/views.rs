//! Views endpoint handlers.
use super::super::*;
use super::super::common::*;

pub(crate) fn get_view_row_count(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(missing_query_error());
    };
    validate_patient_table(&query)?;
    let process_id = required_query(&query, UriQueryKey::PId, "Missing process ID parameter")?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_id",
                "Process ID must be a UUID",
                error.to_string()
            )
        })?;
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
            let value: Value = serde_json
                ::from_slice(&decoded)
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_filter",
                        "Filter must contain valid JSON",
                        error.to_string()
                    )
                })?;
            serde_json
                ::from_value::<FilterContracts::FilterRoot>(value.clone())
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_filter",
                        "Filter JSON has an invalid structure",
                        error.to_string()
                    )
                })?;
            Ok::<Value, PluginEndpointError>(value)
        })
        .transpose()?;
    let include_inactives = parse_include_inactives(&query)?;

    let result = get_view_row_count_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetViewRowCountRequest { process_id, filter, include_inactives })
    ).map_err(|error| operation_error("Failed to load view row count", error.to_string()));
    json_result(result)
}

pub(crate) fn get_view(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(missing_query_error());
    };
    validate_patient_table(&query)?;
    let process_id = required_query(&query, UriQueryKey::PId, "Missing process ID parameter")?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_id",
                "Process ID must be a UUID",
                error.to_string()
            )
        })?;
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
            let value: Value = serde_json
                ::from_slice(&decoded)
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_filter",
                        "Filter must contain valid JSON",
                        error.to_string()
                    )
                })?;
            serde_json
                ::from_value::<FilterContracts::FilterRoot>(value.clone())
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_filter",
                        "Filter JSON has an invalid structure",
                        error.to_string()
                    )
                })?;
            Ok::<Value, PluginEndpointError>(value)
        })
        .transpose()?;
    let include_inactives = parse_include_inactives(&query)?;

    let result = get_process_view_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetProcessViewRequest { process_id, filter, include_inactives })
    ).map_err(|error| {
        match error {
            GetProcessViewError::Source(details) =>
                operation_error("Failed to load view by process data", details),
        }
    });
    json_result::<Vec<ViewByPatient>>(result)
}

fn parse_include_inactives(query: &str) -> Result<bool, PluginEndpointError> {
    optional_bool(
        query,
        UriQueryKey::IncludeInactives,
        DEFAULT_INCLUDE_INACTIVES,
        "includeInactives must be a boolean"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn include_inactives_defaults_to_false() {
        assert!(!parse_include_inactives("pid=11111111-1111-1111-1111-111111111111").unwrap());
    }

    #[test]
    fn include_inactives_accepts_true_and_false_case_insensitively() {
        assert!(parse_include_inactives("includeInactives=TRUE").unwrap());
        assert!(!parse_include_inactives("includeInactives=False").unwrap());
    }

    #[test]
    fn include_inactives_rejects_non_boolean_values() {
        let error = parse_include_inactives("includeInactives=yes").unwrap_err();
        assert_eq!(error.status, 400);
        assert_eq!(error.code, "invalid_query_parameter");
    }
}
