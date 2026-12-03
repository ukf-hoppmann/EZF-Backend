//! Process and form persistence endpoint handlers.
use crate::Api::common::{ json_result, operation_error };
use super::super::*;

#[derive(Debug, Deserialize)]
pub(crate) struct WrapupProcess {
    #[serde(rename = "is_new")]
    is_new: bool,
    #[serde(rename = "process_value_id")]
    process_value_id: String,
    #[serde(rename = "patient_id")]
    patient_id: String,
    #[serde(rename = "process_id")]
    process_id: String,
    #[serde(rename = "process_form")]
    process_form: Form,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WrapupRecursiveProcess {
    #[serde(rename = "is_new")]
    _is_new: bool,
    #[serde(rename = "process_value_id")]
    process_value_id: String,
    #[serde(rename = "patient_id")]
    patient_id: String,
    #[serde(rename = "process_id")]
    _process_id: String,
    #[serde(rename = "child_form")]
    child_form: Form,
}

pub(crate) fn persist_process_template(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let templates: Vec<Process> = serde_json
        ::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_template",
                "The process template is not valid JSON",
                error.to_string()
            )
        })?;

    persist_process_template_with(
        &MolgenProcessTemplatePersistence,
        &request.principal.username,
        &(PersistProcessTemplateRequest { templates })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "process_template_persistence_failed",
            "Failed to persist process template",
            error.to_string()
        )
    })?;

    Ok(PluginEndpointResponse::no_content())
}

pub(crate) fn persist_process_form(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let process: WrapupProcess = serde_json
        ::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_form",
                "The process form request is invalid",
                error.to_string()
            )
        })?;

    let process_value_id = process.process_value_id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_value_id",
                "Process-value ID must be a UUID",
                error.to_string()
            )
        })?;
    let patient_id = process.patient_id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_patient_id",
                "Patient ID must be a UUID",
                error.to_string()
            )
        })?;
    let process_id = process.process_id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_id",
                "Process ID must be a UUID",
                error.to_string()
            )
        })?;

    persist_process_form_with(
        &MolgenFormPersistence,
        &request.principal.username,
        &(PersistProcessFormRequest {
            is_new: process.is_new,
            process_value_id,
            patient_id,
            process_id,
            process_form: process.process_form,
        })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "process_form_persistence_failed",
            "Failed to persist process form",
            error.to_string()
        )
    })?;

    Ok(PluginEndpointResponse::no_content())
}

pub(crate) fn persist_recursive_process_form(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let process: WrapupRecursiveProcess = serde_json
        ::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_recursive_process_form",
                "The recursive process form request is invalid",
                error.to_string()
            )
        })?;

    let process_value_id = process.process_value_id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_value_id",
                "Process-value ID must be a UUID",
                error.to_string()
            )
        })?;
    let patient_id = process.patient_id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_patient_id",
                "Patient ID must be a UUID",
                error.to_string()
            )
        })?;

    persist_recursive_process_form_with(
        &MolgenRecursiveFormPersistence,
        &request.principal.username,
        &(PersistRecursiveProcessFormRequest {
            patient_id,
            process_value_id,
            child_form: process.child_form,
        })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "recursive_process_form_persistence_failed",
            "Failed to persist recursive process form",
            error.to_string()
        )
    })?;

    Ok(PluginEndpointResponse::no_content())
}

#[derive(Debug, Deserialize)]
struct SetProcessValueActiveStatePayload {
    process_value_id: Uuid,
    active: bool,
}

pub(crate) fn set_process_value_active_state(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let payload: SetProcessValueActiveStatePayload = serde_json
        ::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_value_active_state",
                "The process-value active-state request is invalid",
                error.to_string()
            )
        })?;

    let result = set_process_value_active_state_with(
        &MolgenProcessValueActiveStatePersistence,
        &(SetProcessValueActiveStateRequest {
            process_value_id: payload.process_value_id,
            active: payload.active,
        })
    ).map_err(|error| {
        operation_error("Failed to change process-value active state", error.to_string())
    });

    json_result(result)
}
