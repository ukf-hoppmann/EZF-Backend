//! Processes endpoint handlers.
use super::super::*;
use super::super::common::*;

pub(crate) fn get_process_list_by_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(missing_query_error());
    };

    let is_template = required_bool(
        &query,
        UriQueryKey::Template,
        "Missing template flag parameter",
        "Wrong template flag value"
    )?;

    let result = if is_template {
        let include = optional_bool(
            &query,
            UriQueryKey::IncludeInactives,
            DEFAULT_INCLUDE_INACTIVES,
            "Wrong include inactives flag value"
        )?;
        list_process_templates_with(
            &MolgenProcessSource,
            &request.principal.user_id,
            &(ListProcessTemplatesRequest { include_inactive: include })
        ).map_err(|error| {
            operation_error("Failed to load process template list", error.to_string())
        })
    } else {
        let patient_id = required_query(&query, UriQueryKey::PId, "Missing patient ID parameter")?;
        let patient_id = patient_id
            .parse::<Uuid>()
            .map_err(|error| {
                PluginEndpointError::bad_request(
                    "invalid_patient_id",
                    "Patient ID must be a UUID",
                    error.to_string()
                )
            })?;
        list_patient_processes_with(
            &MolgenProcessSource,
            &request.principal.user_id,
            &(ListPatientProcessesRequest { patient_id })
        ).map_err(|error| {
            match error {
                ListPatientProcessesError::Source(details) =>
                    operation_error("Failed to load patient process list", details),
            }
        })
    };
    json_result(result)
}

pub(crate) fn get_process_by_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(missing_query_error());
    };
    let (target, include) = parse_get_process_by_id_request(&query)?;
    let result = get_process_forms_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetProcessFormsRequest { target, include_inactive: include })
    ).map_err(|error| {
        match error {
            GetProcessFormsError::NotFound(id) =>
                PluginEndpointError::not_found(
                    "process_not_found",
                    "The requested process was not found",
                    id.to_string()
                ),
            GetProcessFormsError::Source(details) =>
                operation_error("Failed to load process forms", details),
        }
    });
    json_result(result)
}

pub(crate) fn parse_get_process_by_id_request(
    query: &str
) -> Result<(ProcessFormTarget, bool), PluginEndpointError> {
    let is_template = required_bool(
        query,
        UriQueryKey::Template,
        "Missing template flag parameter",
        "Wrong template flag value"
    )?;
    let id = required_query(query, UriQueryKey::PId, "Missing ID parameter")?;
    let id = id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_id",
                "Process or process-value ID must be a UUID",
                error.to_string()
            )
        })?;

    // Legacy FORMLISTBYPROCESSID semantics only allowed includeInactives for
    // process templates. For a concrete process value the old path always
    // queried with includeInactives=false, even when the parameter was true.
    let include = if is_template {
        optional_bool(
            query,
            UriQueryKey::IncludeInactives,
            DEFAULT_INCLUDE_INACTIVES,
            "Wrong include inactives flag value"
        )?
    } else {
        false
    };

    let target = if is_template {
        ProcessFormTarget::Template { process_id: id }
    } else {
        ProcessFormTarget::ProcessValue { process_value_id: id }
    };

    Ok((target, include))
}
