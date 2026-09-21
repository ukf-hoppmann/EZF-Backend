/// API module for ProcessTracker plugin that handles HTTP endpoint routing and request/response handling.
///
/// This module provides:
/// - Plugin manifest generation with available endpoints and functions
/// - HTTP endpoint handlers for process template and form operations
/// - Query parameter parsing and validation utilities
/// - Integration with the domain layer for business logic execution
///
/// # Endpoints
///
/// ## GET Endpoints
/// - `get-process-list-by-id`: Returns process templates or patient processes
/// - `get-process-by-id`: Returns a single process template or instance
/// - `get-form-by-id`: Returns a template or process form
/// - `get-recursive-form-by-id`: Returns recursive child forms
/// - `get-field-extension`: Returns dynamic field extension values
/// - `get-view-row-count`: Returns process view row count
/// - `get-view`: Returns process-oriented patient view
/// - `export-dataset`: Exports process datasets to files
///
/// ## POST Endpoints
/// - `persist-process-template`: Persists a process template
/// - `persist-process-form`: Persists a process form
/// - `persist-recursive-process-form`: Persists a recursive process form
///
/// # Helper Functions
///
/// - Query parsing: `business_query()`, `required_query()`, `optional_query()`
/// - Type conversion: `required_bool()`, `optional_bool()`
/// - Validation: `validate_patient_table()`
/// - Repository operations: `repository_json()`, `parse_result()`
/// - Response formatting: `json_optional()`, `error_data()`
///
/// # Constants
///
/// - `JSON_BODY_LIMIT`: Maximum JSON payload size (16 MB)
/// - `DEFAULT_INCLUDE_INACTIVES`: Default flag for including inactive records (false)
use base64::{ Engine, engine::general_purpose };
use Common::{
    Database::{ UriExtensionQueryKey, UriQueryKey },
    Helper::Functions::DecodeBase64,
    Net::get_url_query_value_by_key,
};
use Entities::{
    Data::{
        Error::ErrorData,
        FieldExtensions::FieldExtensions,
        FormCore::Form,
        PersistCore::PersistData,
        ProcessCore::Process,
        Result::ResultData,
        ViewByProcessCore::ViewByPatient,
    },
    Interfaces::IData::IData,
};
use Infrastructure::Datasource::{ VerifiedTables, WriteToDBType };
use UseCases::{
    Interfaces::IPlugin::IPlugin,
    Plugin::ApiContract::{
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginKind,
        PluginManifest,
        get,
        post,
    },
    Protocol::ProcessTrackerFuncton,
};
use serde::{ Deserialize, de::DeserializeOwned };
use serde_json::{ json, Value };
use uuid::Uuid;
use crate::{
    Adapters::{ Molgen::MolgenProcessSource, MolgenFormPersistence::MolgenFormPersistence },
    Application::{
        field_extensions::{ GetFieldExtensionRequest, get_field_extension_with },
        form_fields::{ FormFieldTarget, GetFormFieldsRequest, get_form_fields_with },
        form_lists::{ GetProcessFormsRequest, ProcessFormTarget, get_process_forms_with },
        patient_processes::{ ListPatientProcessesRequest, list_patient_processes_with },
        persist_process_form::{ PersistProcessFormRequest, persist_process_form_with },
        process_templates::{ ListProcessTemplatesRequest, list_process_templates_with },
        recursive_form_fields::{ GetRecursiveFormFieldsRequest, get_recursive_form_fields_with },
        process_view::{ GetProcessViewRequest, get_process_view_with },
        view_row_count::{ GetViewRowCountRequest, get_view_row_count_with },
        dataset_export::{ ExportDatasetRequest, export_dataset_with },
    },
    ProcessTracker,
};

const TITLE: &str = "Process tracking";
const DEFAULT_INCLUDE_INACTIVES: bool = false;

#[derive(Debug, Deserialize)]
struct WrapupProcess {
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
struct WrapupRecursiveProcess {
    #[serde(rename = "is_new")]
    is_new: bool,
    #[serde(rename = "process_value_id")]
    process_value_id: String,
    #[serde(rename = "patient_id")]
    patient_id: String,
    #[serde(rename = "process_id")]
    process_id: String,
    #[serde(rename = "child_form")]
    child_form: Form,
}

fn process_form_example(
    form_name: &str,
    form_value_id: Option<&str>,
    parent_form_value_id: Option<&str>
) -> Value {
    json!({
        "form_id": "11111111-1111-1111-1111-111111111111",
        "form_name": form_name,
        "form_label": "Example form",
        "parent_form_value_id": parent_form_value_id,
        "form_value_id": form_value_id,
        "form_position": 0,
        "active": true,
        "created_at": null,
        "form_fields": [
            {
                "field_id": "22222222-2222-2222-2222-222222222222",
                "field_name": "Diagnosis",
                "field_abbreviation": "DX",
                "field_label": "Diagnosis",
                "field_type": "str",
                "field_value": "Example value",
                "field_order": 0,
                "active": true
            }
        ]
    })
}

fn process_template_request_example() -> Value {
    json!([
        {
            "process_id": "33333333-3333-3333-3333-333333333333",
            "process_name": "Example process",
            "process_value_id": null,
            "current_step": 0,
            "active": true,
            "created_at": null,
            "forms": [
                process_form_example("Example process|$|Example form", None, None)
            ]
        }
    ])
}

fn persist_process_form_request_example() -> Value {
    json!({
        "is_new": true,
        "process_value_id": "44444444-4444-4444-4444-444444444444",
        "patient_id": "55555555-5555-5555-5555-555555555555",
        "process_id": "33333333-3333-3333-3333-333333333333",
        "process_form": process_form_example(
            "Example process|$|Example form",
            Some("66666666-6666-6666-6666-666666666666"),
            None
        )
    })
}

fn persist_recursive_process_form_request_example() -> Value {
    json!({
        "is_new": true,
        "process_value_id": "44444444-4444-4444-4444-444444444444",
        "patient_id": "55555555-5555-5555-5555-555555555555",
        "process_id": "33333333-3333-3333-3333-333333333333",
        "child_form": process_form_example(
            "Example process|$|Parent form|$|Child form",
            Some("77777777-7777-7777-7777-777777777777"),
            Some("66666666-6666-6666-6666-666666666666")
        )
    })
}

pub(crate) fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "ProcessTracker",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain
    );

    manifest.functions = [
        ProcessTrackerFuncton::GetTemplateProcessList,
        ProcessTrackerFuncton::GetFormListByProcessId,
        ProcessTrackerFuncton::GetFormFieldsByFormId,
        ProcessTrackerFuncton::GetRecursiveFormFieldsByFormId,
        ProcessTrackerFuncton::GetFieldExtension,
        ProcessTrackerFuncton::GetProcessListByPatientId,
        ProcessTrackerFuncton::GetViewByProcessIdRowCount,
        ProcessTrackerFuncton::GetViewByProcessId,
        ProcessTrackerFuncton::DatasetExporter,
        ProcessTrackerFuncton::PersistProcessForm,
        ProcessTrackerFuncton::PersistRecursiveProcessForm,
        ProcessTrackerFuncton::ProcessTemplateImporter,
        ProcessTrackerFuncton::DatasetImporter,
        ProcessTrackerFuncton::PersistAllPatientsForAnalysis,
    ]
        .into_iter()
        .map(|function| function.to_string())
        .collect();

    manifest.endpoints = vec![
        get(
            TITLE,
            "get-process-list-by-id",
            "/getProcessListById",
            "Returns process templates or patient processes",
            Some("Query: template=(true/false)[&pid={None/patientId}]"),
            true
        ),
        get(
            TITLE,
            "get-process-by-id",
            "/getProcessById",
            "Returns one process template or process instance",
            Some("Query: template=(true/false)&pid={processId/processValueId}"),
            true
        ),
        get(
            TITLE,
            "get-form-by-id",
            "/getFormById",
            "Returns one template or process form",
            Some("Query: template=(true/false)&pid={processId/processValueId}&fid={formId}"),
            true
        ),
        get(
            TITLE,
            "get-recursive-form-by-id",
            "/getRecursiveFormById",
            "Returns recursive child forms",
            Some(
                "Query: pid={processId/processValueId}&fid={formId}&pfvid={parentFormValueId}&cfvid={childFormValueId}"
            ),
            true
        ),
        get(
            TITLE,
            "get-field-extension",
            "/getFieldExtension",
            "Returns dynamic field extension values",
            Some(
                "Query: formid={formId}&fieldid={fieldId}&optionnames={optionNames}[&formvalueid={formValueId}]"
            ),
            true
        ),
        get(
            TITLE,
            "get-view-row-count",
            "/getViewByProcessIdRowCount",
            "Returns the process view row count",
            Some("Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"),
            false
        ),
        get(
            TITLE,
            "get-view",
            "/getViewByProcessId",
            "Returns the process-oriented patient view",
            Some("Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"),
            false
        ),
        post(
            TITLE,
            "persist-process-template",
            "/persistProcessTemplate",
            "Persists a process template",
            None
        )
            .request_body_description(
                "A JSON array containing one or more process templates with their forms and fields"
            )
            .request_body_example(process_template_request_example()),
        post(TITLE, "persist-process-form", "/persistProcessForm", "Persists a process form", None)
            .request_body_description(
                "Process and patient identifiers together with the form values to persist"
            )
            .request_body_example(persist_process_form_request_example()),
        post(
            TITLE,
            "persist-recursive-process-form",
            "/persistRecursiveProcessForm",
            "Persists a recursive process form",
            None
        )
            .request_body_description(
                "Process and patient identifiers together with the recursive child form values to persist"
            )
            .request_body_example(persist_recursive_process_form_request_example()),
        post(
            TITLE,
            "export-dataset",
            "/exportDataset",
            "Exports process datasets to files",
            Some("Query: path={directory}[&template={true/false}]")
        ).query_parameter(
            UseCases::Plugin::ApiContract::PluginQueryParameterDescriptor
                ::required("query")
                .documented("Export directory and optional template flag")
                .multiline()
        )
    ];

    manifest
}

pub(crate) fn handle(
    plugin: &mut ProcessTracker,
    request: PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-process-list-by-id" => get_process_list_by_id(&request),
        "get-process-by-id" => get_process_by_id(&request),
        "get-form-by-id" => get_form_by_id(&request),
        "get-recursive-form-by-id" => get_recursive_form_by_id(&request),
        "get-field-extension" => get_field_extension(&request),
        "get-view-row-count" => get_view_row_count(&request),
        "get-view" => get_view(&request),
        "export-dataset" => export_dataset(&request),
        "persist-process-template" => persist_process_template(plugin, &request),
        "persist-process-form" => persist_process_form(&request),
        "persist-recursive-process-form" => persist_recursive_process_form(plugin, &request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}

fn business_query(request: &PluginEndpointRequest) -> Option<String> {
    let raw = match request.raw_query.as_deref()?.split_once('=') {
        Some((_, value)) => value.to_string(),
        _ => request.raw_query.as_deref()?.to_string(),
    };

    let decoded_query = urlencoding::decode(&raw).ok()?.to_string();
    get_url_query_value_by_key(&decoded_query, "query").or_else(|| Some(decoded_query))
}

fn business_query_lower(request: &PluginEndpointRequest) -> Option<String> {
    business_query(request).map(|query| query.to_lowercase())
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

    get_url_query_value_by_key(&decoded_query, &key.to_string().to_lowercase()).ok_or_else(|| {
        PluginEndpointError::bad_request("missing_query_parameter", message, key.to_string())
    })
}

fn optional_query(query: &str, key: impl ToString) -> Option<String> {
    let decoded_query = urlencoding::decode(query).ok()?.to_string();
    get_url_query_value_by_key(&decoded_query, &key.to_string().to_lowercase())
}

fn required_bool(
    query: &str,
    key: impl ToString,
    missing: &str,
    invalid: &str
) -> Result<bool, PluginEndpointError> {
    let value = required_query(query, key, missing)?;
    value
        .parse::<bool>()
        .map_err(|error| {
            PluginEndpointError::bad_request("invalid_query_parameter", invalid, error.to_string())
        })
}

fn optional_bool(
    query: &str,
    key: impl ToString,
    default: bool,
    invalid: &str
) -> Result<bool, PluginEndpointError> {
    let value = optional_query(query, key).unwrap_or_else(|| default.to_string());
    value
        .parse::<bool>()
        .map_err(|error| {
            PluginEndpointError::bad_request("invalid_query_parameter", invalid, error.to_string())
        })
}

fn validate_patient_table(query: &str) -> Result<(), PluginEndpointError> {
    let table = required_query(
        query,
        UriQueryKey::Table,
        "Table name is missing for this operation"
    )?;
    match table.to_uppercase().parse::<VerifiedTables>() {
        Ok(VerifiedTables::PATIENTS) => Ok(()),
        _ =>
            Err(
                PluginEndpointError::bad_request(
                    "unsupported_table",
                    "'patients' table only is supported for this operation",
                    table
                )
            ),
    }
}

fn repository_json(
    plugin: &mut ProcessTracker,
    user: &str,
    function: ProcessTrackerFuncton,
    params: &str
) -> Result<String, ErrorData> {
    let function_name = function.to_string();
    let protocol = plugin.buildProtocol(&function_name, params);
    plugin.domainSetup(None, &protocol);
    let response = plugin
        .getDomain()
        .apply(user)
        .map_err(|error| { error_data("Plugin operation failed", error.to_string()) })?;
    if !response.hasRepository() {
        return Err(error_data("Plugin returned no result", function_name));
    }
    response
        .getRepository()
        .to_json(true)
        .map_err(|error| { error_data("Plugin result could not be serialized", error.to_string()) })
}

fn parse_result<T: DeserializeOwned>(
    plugin: &mut ProcessTracker,
    user: &str,
    function: ProcessTrackerFuncton,
    params: &str,
    message: &str
) -> Result<T, ErrorData> {
    let json = repository_json(plugin, user, function, params)?;
    serde_json::from_str::<T>(&json).map_err(|error| error_data(message, error.to_string()))
}

fn error_data(message: &str, details: impl Into<String>) -> ErrorData {
    ErrorData {
        userMessage: message.to_owned(),
        detailedMessage: Some(details.into()),
    }
}

fn json_optional<T: serde::Serialize>(
    value: Result<T, ErrorData>
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    PluginEndpointResponse::json(200, &value.ok())
}

fn get_process_list_by_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query_lower(request) else {
        return PluginEndpointResponse::json(200, &Option::<Vec<Process>>::None);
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
        ).map_err(|error| { error_data("Failed to load process template list", error.to_string()) })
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
        ).map_err(|error| { error_data("Failed to load patient process list", error.to_string()) })
    };
    json_optional(result)
}

fn get_process_by_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query_lower(request) else {
        return PluginEndpointResponse::json(200, &Option::<Process>::None);
    };
    let is_template = required_bool(
        &query,
        UriQueryKey::Template,
        "Missing template flag parameter",
        "Wrong template flag value"
    )?;
    let id = required_query(&query, UriQueryKey::PId, "Missing ID parameter")?;
    let id = id
        .parse::<Uuid>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_id",
                "Process or process-value ID must be a UUID",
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
        ProcessFormTarget::Template { process_id: id }
    } else {
        ProcessFormTarget::ProcessValue { process_value_id: id }
    };
    let result = get_process_forms_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetProcessFormsRequest { target, include_inactive: include })
    ).map_err(|error| error_data("Failed to load process forms", error.to_string()));
    json_optional(result)
}

fn get_form_by_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query_lower(request) else {
        return PluginEndpointResponse::json(200, &Option::<Form>::None);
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
    ).map_err(|error| error_data("Failed to load form fields", error.to_string()));
    json_optional(result)
}

fn get_recursive_form_by_id(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query_lower(request) else {
        return PluginEndpointResponse::json(200, &Option::<Vec<Form>>::None);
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
    ).map_err(|error| error_data("Failed to load recursive form fields", error.to_string()));
    json_optional(result)
}

fn get_field_extension(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query_lower(request) else {
        return PluginEndpointResponse::json(200, &Option::<FieldExtensions>::None);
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
    ).map_err(|error| error_data("Failed to load field extension", error.to_string()));
    json_optional(result)
}

fn get_view_row_count(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return PluginEndpointResponse::json(200, &Option::<u32>::None);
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
            let decoded = DecodeBase64(&encoded).map_err(|error| {
                PluginEndpointError::bad_request(
                    "invalid_filter",
                    "Filter must be Base64-encoded JSON",
                    error.to_string()
                )
            })?;
            serde_json
                ::from_slice(&decoded)
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_filter",
                        "Filter must contain valid JSON",
                        error.to_string()
                    )
                })
        })
        .transpose()?;

    let result = get_view_row_count_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetViewRowCountRequest { process_id, filter })
    ).map_err(|error| error_data("Failed to load view row count", error.to_string()));
    json_optional(result)
}

fn get_view(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return PluginEndpointResponse::json(200, &Option::<Vec<ViewByPatient>>::None);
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
            let decoded = DecodeBase64(&encoded).map_err(|error| {
                PluginEndpointError::bad_request(
                    "invalid_filter",
                    "Filter must be Base64-encoded JSON",
                    error.to_string()
                )
            })?;
            serde_json
                ::from_slice(&decoded)
                .map_err(|error| {
                    PluginEndpointError::bad_request(
                        "invalid_filter",
                        "Filter must contain valid JSON",
                        error.to_string()
                    )
                })
        })
        .transpose()?;

    let result = get_process_view_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetProcessViewRequest { process_id, filter })
    ).map_err(|error| error_data("Failed to load view by process data", error.to_string()));
    json_optional::<Vec<ViewByPatient>>(result)
}

fn export_dataset(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(
            PluginEndpointError::bad_request(
                "missing_export_query",
                "Export directory is missing",
                "Expected path=<directory>"
            )
        );
    };
    let path = required_query(&query, "path", "Missing export directory parameter")?;
    let template = optional_query(&query, "template")
        .unwrap_or_else(|| "false".to_owned())
        .parse::<bool>()
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_template_flag",
                "Template flag must be true or false",
                error.to_string()
            )
        })?;
    let result = export_dataset_with(
        &MolgenProcessSource,
        &request.principal.username,
        &(ExportDatasetRequest { path: std::path::PathBuf::from(path), template })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "dataset_export_failed",
            "Dataset export failed",
            error.to_string()
        )
    })?;
    PluginEndpointResponse::json(200, &result)
}

fn persist_process_template(
    plugin: &mut ProcessTracker,
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let template: Value = serde_json
        ::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_process_template",
                "The process template is not valid JSON",
                error.to_string()
            )
        })?;
    let params = format!(
        "{};{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
        request.principal.user_id,
        general_purpose::STANDARD.encode(template.to_string()),
        WriteToDBType::InsertProcess,
        WriteToDBType::InsertForm,
        WriteToDBType::InsertField,
        WriteToDBType::InsertEnumOption,
        WriteToDBType::InsertFieldOption,
        WriteToDBType::InsertFormField,
        WriteToDBType::InsertProcessForms,
        WriteToDBType::InsertFormFormFields,
        WriteToDBType::UpdateFormFormFields
    );
    let result = repository_json(
        plugin,
        &request.principal.user_id,
        ProcessTrackerFuncton::ProcessTemplateImporter,
        &params
    )
        .and_then(|json| {
            if serde_json::from_str::<ResultData>(&json).is_ok() {
                Ok(None)
            } else {
                serde_json
                    ::from_str::<ErrorData>(&json)
                    .map(Some)
                    .map_err(|error|
                        error_data("Invalid process template persistence result", error.to_string())
                    )
            }
        })
        .unwrap_or_else(|error| Some(error));
    PluginEndpointResponse::json(200, &result)
}

fn persist_process_form(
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

    let result = persist_process_form_with(
        &MolgenFormPersistence,
        &request.principal.username,
        &(PersistProcessFormRequest {
            is_new: process.is_new,
            process_value_id,
            patient_id,
            process_id,
            process_form: process.process_form,
        })
    );

    let error = result
        .err()
        .map(|error| { error_data("Failed to persist process form", error.to_string()) });
    PluginEndpointResponse::json(200, &error)
}

fn persist_recursive_process_form(
    plugin: &mut ProcessTracker,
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
    persist_form(
        plugin,
        request,
        ProcessTrackerFuncton::PersistRecursiveProcessForm,
        process.is_new,
        &process.process_value_id,
        &process.patient_id,
        &process.process_id,
        &process.child_form
    )
}

fn persist_form(
    plugin: &mut ProcessTracker,
    request: &PluginEndpointRequest,
    function: ProcessTrackerFuncton,
    is_new: bool,
    process_value_id: &str,
    patient_id: &str,
    process_id: &str,
    form: &Form
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let result: Result<PersistData, ErrorData> = form
        .to_json()
        .map_err(|error| error_data("Failed to serialize process form", error.to_string()))
        .and_then(|json| {
            let params = format!(
                "{};{};{};{};{};{}:{}:{}:{}:{}:{}:{}",
                request.principal.user_id,
                is_new,
                process_value_id,
                patient_id,
                process_id,
                general_purpose::STANDARD.encode(json),
                WriteToDBType::InsertProcessValues,
                WriteToDBType::UpdateProcessValues,
                WriteToDBType::InsertFormValues,
                WriteToDBType::UpdateFormValues,
                WriteToDBType::InsertFormFormValues,
                WriteToDBType::UpdateFormFormValues
            );
            parse_result(
                plugin,
                &request.principal.user_id,
                function,
                &params,
                "Failed to parse persisted process form data"
            )
        });

    let error = match result {
        Ok(value) => value.error,
        Err(error) => Some(error),
    };
    PluginEndpointResponse::json(200, &error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_exports_expected_routes_and_functions() {
        let manifest = manifest();
        assert!(manifest.functions.contains(&"GetProcessListByPatientId".to_owned()));
        assert!(manifest.endpoints.iter().any(|endpoint| endpoint.path == "/persistProcessForm"));

        let process_list = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getProcessListById")
            .expect("process list endpoint is missing");
        assert_eq!(process_list.query_parameters.len(), 1);
        assert_eq!(process_list.query_parameters[0].name, "query");
        assert!(process_list.query_parameters[0].required);
        assert!(process_list.query_parameters[0].multiline);

        let process_view = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getViewByProcessId")
            .expect("process view endpoint is missing");
        assert_eq!(process_view.query_parameters.len(), 1);
        assert!(!process_view.query_parameters[0].required);

        let template_endpoint = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/persistProcessTemplate")
            .expect("process template endpoint is missing");
        let template_example = template_endpoint.request_body
            .as_ref()
            .and_then(|body| body.example.as_ref())
            .expect("process template example is missing");
        let templates: Vec<Process> = serde_json
            ::from_value(template_example.clone())
            .expect("process template example does not match Vec<Process>");
        assert_eq!(templates.len(), 1);

        let process_endpoint = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/persistProcessForm")
            .expect("process form endpoint is missing");
        let process_example = process_endpoint.request_body
            .as_ref()
            .and_then(|body| body.example.as_ref())
            .expect("process form example is missing");
        serde_json
            ::from_value::<WrapupProcess>(process_example.clone())
            .expect("process form example does not match WrapupProcess");

        let recursive_endpoint = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/persistRecursiveProcessForm")
            .expect("recursive process form endpoint is missing");
        let recursive_example = recursive_endpoint.request_body
            .as_ref()
            .and_then(|body| body.example.as_ref())
            .expect("recursive process form example is missing");
        serde_json
            ::from_value::<WrapupRecursiveProcess>(recursive_example.clone())
            .expect("recursive process form example does not match WrapupRecursiveProcess");
    }
}
