//! Trees endpoint handlers.
use super::super::*;
use super::super::common::*;

pub(crate) fn require_single_process_template_tree(
    trees: Vec<Value>,
    process_id: Uuid
) -> Result<Value, PluginEndpointError> {
    match trees.len() {
        0 =>
            Err(
                PluginEndpointError::not_found(
                    "process_template_not_found",
                    "The requested process template was not found",
                    process_id.to_string()
                )
            ),
        1 => Ok(trees.into_iter().next().expect("one tree was checked")),
        count =>
            Err(
                operation_error(
                    "Failed to load process template tree",
                    format!("expected one process template for {process_id}, received {count}")
                )
            ),
    }
}

pub(crate) fn require_single_process_value_tree(
    trees: Vec<Value>,
    process_value_id: Uuid
) -> Result<Value, PluginEndpointError> {
    match trees.len() {
        0 =>
            Err(
                PluginEndpointError::not_found(
                    "process_value_not_found",
                    "The requested process value was not found",
                    process_value_id.to_string()
                )
            ),
        1 => Ok(trees.into_iter().next().expect("one tree was checked")),
        count =>
            Err(
                operation_error(
                    "Failed to load process-value tree",
                    format!("expected one process value for {process_value_id}, received {count}")
                )
            ),
    }
}

pub(crate) fn get_tree_by_process_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = request.raw_query.as_deref() else {
        return Err(
            PluginEndpointError::bad_request(
                "missing_query_parameter",
                "Process ID is missing",
                "Expected pid=<process definition UUID>"
            )
        );
    };

    let (process_id, include_inactive) = parse_process_tree_query(query)?;
    let trees = get_process_tree_with(
        &MolgenProcessSource,
        &(GetProcessTreeRequest {
            target: ProcessTreeTarget::Template { process_id, include_inactive },
        })
    ).map_err(|error| {
        match error {
            GetProcessTreeError::Source(details) =>
                operation_error("Failed to load process template tree", details),
        }
    })?;

    // A process definition ID identifies exactly one template. Return that JSON
    // object directly rather than wrapping it in a one-element array.
    let tree = require_single_process_template_tree(trees, process_id)?;
    json_result(Ok(tree))
}

pub(crate) fn get_tree_by_process_value_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = request.raw_query.as_deref() else {
        return Err(
            PluginEndpointError::bad_request(
                "missing_query_parameter",
                "Process value ID is missing",
                "Expected pid=<process-value UUID>"
            )
        );
    };

    let process_value_id = parse_process_value_tree_query(query)?;
    let trees = get_process_tree_with(
        &MolgenProcessSource,
        &(GetProcessTreeRequest {
            target: ProcessTreeTarget::ProcessValue { process_value_id },
        })
    ).map_err(|error| {
        match error {
            GetProcessTreeError::Source(details) =>
                operation_error("Failed to load process-value tree", details),
        }
    })?;

    // A process-value UUID identifies exactly one instance. Return the JSON object
    // directly, matching the process-template tree endpoint's response shape.
    let tree = require_single_process_value_tree(trees, process_value_id)?;
    json_result(Ok(tree))
}

pub(crate) fn parse_process_tree_query(query: &str) -> Result<(Uuid, bool), PluginEndpointError> {
    let mut id = None;
    let mut include_inactive = false;
    let mut include_seen = false;

    for (key, value) in parse_form_urlencoded(query.as_bytes()) {
        if key.eq_ignore_ascii_case("pid") {
            if id.is_some() {
                return Err(
                    PluginEndpointError::bad_request(
                        "invalid_query_parameter",
                        "The pid query parameter must occur only once",
                        "Expected exactly one pid=<process UUID> parameter"
                    )
                );
            }
            id = Some(value.into_owned());
        } else if key.eq_ignore_ascii_case("includeInactives") {
            if include_seen {
                return Err(
                    PluginEndpointError::bad_request(
                        "invalid_query_parameter",
                        "The includeInactives query parameter must occur only once",
                        "Expected at most one includeInactives=true/false parameter"
                    )
                );
            }
            include_seen = true;
            include_inactive = if value.eq_ignore_ascii_case("true") {
                true
            } else if value.eq_ignore_ascii_case("false") {
                false
            } else {
                return Err(
                    PluginEndpointError::bad_request(
                        "invalid_query_parameter",
                        "includeInactives must be either true or false",
                        value.into_owned()
                    )
                );
            };
        } else {
            return Err(
                PluginEndpointError::bad_request(
                    "invalid_query_parameter",
                    "Unsupported query parameter",
                    "Supported query parameters are pid and includeInactives"
                )
            );
        }
    }

    let raw_id = id.ok_or_else(||
        PluginEndpointError::bad_request(
            "missing_query_parameter",
            "Process ID is missing",
            "Expected pid=<process definition UUID>"
        )
    )?;
    let id = raw_id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_id",
                "Process ID must be a UUID",
                error.to_string()
            )
        })?;

    Ok((id, include_inactive))
}

pub(crate) fn parse_process_value_tree_query(query: &str) -> Result<Uuid, PluginEndpointError> {
    let mut id = None;
    for (key, value) in parse_form_urlencoded(query.as_bytes()) {
        if !key.eq_ignore_ascii_case("pid") {
            return Err(
                PluginEndpointError::bad_request(
                    "invalid_query_parameter",
                    "Unsupported query parameter",
                    "Supported query parameter is pid"
                )
            );
        }
        if id.is_some() {
            return Err(
                PluginEndpointError::bad_request(
                    "invalid_query_parameter",
                    "The pid query parameter must occur only once",
                    "Expected exactly one pid=<process-value UUID> parameter"
                )
            );
        }
        id = Some(value.into_owned());
    }

    let raw_id = id.ok_or_else(||
        PluginEndpointError::bad_request(
            "missing_query_parameter",
            "Process value ID is missing",
            "Expected pid=<process-value UUID>"
        )
    )?;
    raw_id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_value_id",
                "Process value ID must be a UUID",
                error.to_string()
            )
        })
}
