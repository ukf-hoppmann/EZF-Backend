use base64::{ engine::general_purpose, Engine };
use form_urlencoded::parse as parse_form_urlencoded;
use crate::Entities::{ form::Form, process::Process, process_view::ViewByPatient };
use ProcessDatasetContracts::DatasetTransferContract::{
    DATASET_IMPORT_ENDPOINT_ID,
    DATASET_IMPORT_PATH,
    DATASET_EXPORT_ENDPOINT_ID,
    DATASET_EXPORT_PATH,
    DATASET_IMPORT_DATA_QUERY_PARAMETER,
    DATASET_EXPORT_PATH_QUERY_PARAMETER,
    DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER,
    DATASET_TRANSFER_CONTRACT_VERSION_QUERY_PARAMETER,
    DatasetImportResponse,
    DatasetExportResponse,
    decode_import_dataset,
};
use PluginContracts::ApiContract::{
    PluginEndpointError,
    PluginEndpointRequest,
    PluginEndpointResponse,
    PluginKind,
    PluginManifest,
    post,
};
use serde::Deserialize;
use serde_json::{ json, Value };
use uuid::Uuid;
use crate::{
    Adapters::{
        Reading::Molgen::MolgenProcessSource,
        Writing::{
            MolgenDatasetImport::MolgenDatasetImport,
            MolgenFormPersistence::MolgenFormPersistence,
            MolgenProcessTemplatePersistence::MolgenProcessTemplatePersistence,
            MolgenProcessValueActiveStatePersistence::MolgenProcessValueActiveStatePersistence,
            MolgenRecursiveFormPersistence::MolgenRecursiveFormPersistence,
        },
    },
    Application::{
        dataset_export::{ ExportDatasetRequest, export_dataset_with },
        dataset_import::{ ImportDatasetRequest, import_dataset_with },
        process_tree::{
            GetProcessTreeError,
            GetProcessTreeRequest,
            ProcessTreeTarget,
            get_process_tree_with,
        },
        field_extensions::{
            GetFieldExtensionError,
            GetFieldExtensionRequest,
            get_field_extension_with,
        },
        form_fields::{
            FormFieldTarget,
            GetFormFieldsError,
            GetFormFieldsRequest,
            get_form_fields_with,
        },
        form_lists::{
            GetProcessFormsError,
            GetProcessFormsRequest,
            ProcessFormTarget,
            get_process_forms_with,
        },
        patient_processes::{
            ListPatientProcessesError,
            ListPatientProcessesRequest,
            list_patient_processes_with,
        },
        persist_process_form::{ PersistProcessFormRequest, persist_process_form_with },
        persist_process_template::{ PersistProcessTemplateRequest, persist_process_template_with },
        set_process_value_active_state::{
            SetProcessValueActiveStateRequest,
            set_process_value_active_state_with,
        },
        persist_recursive_process_form::{
            PersistRecursiveProcessFormRequest,
            persist_recursive_process_form_with,
        },
        process_templates::{ ListProcessTemplatesRequest, list_process_templates_with },
        process_view::{ GetProcessViewError, GetProcessViewRequest, get_process_view_with },
        recursive_form_fields::{ GetRecursiveFormFieldsRequest, get_recursive_form_fields_with },
        view_row_count::{ GetViewRowCountRequest, get_view_row_count_with },
    },
};

mod common;
mod handlers;
mod manifest;
#[cfg(test)]
mod tests;

/// Builds the public ProcessTracker plugin manifest.
pub(crate) fn manifest() -> PluginManifest {
    manifest::manifest()
}

/// Dispatches a validated manifest endpoint to its responsibility-specific handler.
pub(crate) fn handle(
    request: PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-tree-by-process-id" => handlers::get_tree_by_process_id(&request),
        "get-tree-by-process-value-id" => handlers::get_tree_by_process_value_id(&request),
        "get-process-list-by-id" => handlers::get_process_list_by_id(&request),
        "get-process-by-id" => handlers::get_process_by_id(&request),
        "get-form-by-id" => handlers::get_form_by_id(&request),
        "get-recursive-form-by-id" => handlers::get_recursive_form_by_id(&request),
        "get-field-extension" => handlers::get_field_extension(&request),
        "get-view-row-count" => handlers::get_view_row_count(&request),
        "get-view" => handlers::get_view(&request),
        DATASET_EXPORT_ENDPOINT_ID => handlers::export_dataset(&request),
        DATASET_IMPORT_ENDPOINT_ID => handlers::import_dataset(&request),
        "persist-process-template" => handlers::persist_process_template(&request),
        "persist-process-form" => handlers::persist_process_form(&request),
        "persist-recursive-process-form" => handlers::persist_recursive_process_form(&request),
        "set-process-value-active-state" => handlers::set_process_value_active_state(&request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}
