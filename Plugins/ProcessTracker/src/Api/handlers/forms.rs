//! Forms endpoint handlers.
use super::super::*;
use super::super::common::*;

pub(crate) fn get_form_by_id(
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
    let process_id = required_query(&query, UriQueryKey::PId, "Missing ID parameter")?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_id",
                "Process or process-value ID must be a UUID",
                error.to_string()
            )
        })?;
    let form_id = required_query(&query, UriQueryKey::FId, "Missing form ID parameter")?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_form_id",
                "Form ID must be a UUID",
                error.to_string()
            )
        })?;
    let include = if is_template {
        optional_bool(
            &query,
            UriQueryKey::IncludeInactives,
            DEFAULT_INCLUDE_INACTIVES,
            "Wrong include inactives flag value"
        )?
    } else {
        false
    };
    let target = if is_template {
        FormFieldTarget::Template { process_id }
    } else {
        FormFieldTarget::ProcessValue { process_value_id: process_id }
    };
    let result = get_form_fields_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetFormFieldsRequest { target, form_id, include_inactive: include })
    ).map_err(|error| {
        match error {
            GetFormFieldsError::NotFound(id) =>
                PluginEndpointError::not_found(
                    "form_not_found",
                    "The requested form was not found",
                    id.to_string()
                ),
            GetFormFieldsError::Source(details) =>
                operation_error("Failed to load form fields", details),
        }
    });
    json_result(result)
}

pub(crate) fn get_recursive_form_by_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(missing_query_error());
    };
    let process_value_id = required_query(&query, UriQueryKey::PId, "Missing ID parameter")?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_value_id",
                "Process-value ID must be a UUID",
                error.to_string()
            )
        })?;
    let form_id = required_query(&query, UriQueryKey::FId, "Missing form ID parameter")?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_form_id",
                "Form ID must be a UUID",
                error.to_string()
            )
        })?;
    let parent_id = required_query(&query, UriQueryKey::PFvId, "Missing parent value Id parameter")?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_parent_form_value_id",
                "Parent form-value ID must be a UUID",
                error.to_string()
            )
        })?;
    let child_id = optional_query(&query, UriQueryKey::CFvId)
        .map(|value| {
            value
                .parse::<Uuid>()
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_child_form_value_id",
                        "Child form-value ID must be a UUID",
                        error.to_string()
                    )
                })
        })
        .transpose()?;
    let result = get_recursive_form_fields_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetRecursiveFormFieldsRequest {
            process_value_id,
            form_id,
            parent_form_value_id: parent_id,
            child_form_value_id: child_id,
        })
    ).map_err(|error| {
        match error {
            crate::Application::recursive_form_fields::GetRecursiveFormFieldsError::NotFound(
                id,
            ) => {
                PluginEndpointError::not_found(
                    "recursive_form_not_found",
                    "The requested recursive form was not found",
                    id.to_string()
                )
            }
            crate::Application::recursive_form_fields::GetRecursiveFormFieldsError::Source(
                details,
            ) => {
                operation_error("Failed to load recursive form fields", details)
            }
        }
    });
    json_result(result)
}

pub(crate) fn get_field_extension(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(missing_query_error());
    };
    let form_id = required_query(&query, UriExtensionQueryKey::FormId, "Missing form id parameter")?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_form_id",
                "Form ID must be a UUID",
                error.to_string()
            )
        })?;
    let field_id = required_query(
        &query,
        UriExtensionQueryKey::FieldId,
        "Missing field id parameter"
    )?
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_field_id",
                "Field ID must be a UUID",
                error.to_string()
            )
        })?;
    let option_names = required_query(
        &query,
        UriExtensionQueryKey::OptionNames,
        "Missing option name parameter"
    )?
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect();
    let form_value_id = optional_query(&query, UriExtensionQueryKey::FormValueId)
        .map(|value| {
            value
                .parse::<Uuid>()
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_form_value_id",
                        "Form-value ID must be a UUID",
                        error.to_string()
                    )
                })
        })
        .transpose()?;
    let result = get_field_extension_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetFieldExtensionRequest { form_id, field_id, option_names, form_value_id })
    ).map_err(|error| {
        match error {
            GetFieldExtensionError::NotFound(id) =>
                PluginEndpointError::not_found(
                    "field_extension_not_found",
                    "No field extensions were found",
                    id.to_string()
                ),
            GetFieldExtensionError::Source(details) =>
                operation_error("Failed to load field extension", details),
        }
    });
    json_result(result)
}
