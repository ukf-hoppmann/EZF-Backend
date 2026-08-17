//! API surface for the `ProcessTracker` plugin.
//!
//! This module defines:
//! - The plugin manifest (`manifest`) with all exported domain functions and HTTP endpoints.
//! - Endpoint routing (`handle`) from `endpoint_id` to concrete handlers.
//! - Query parsing/validation helpers for required/optional values and booleans.
//! - Shared repository execution/parsing helpers to invoke domain protocols and deserialize results.
//! - HTTP handlers for reading process/form/view data and persisting templates/forms.
//! - Redirect helpers for test/example routes.
//!
//! ## Behavior overview
//! - Read endpoints return `200` with `Option<T>` payloads (`None` when not found/invalid context).
//! - Persistence endpoints also return `200`, encoding operation errors in the JSON body (`Option<ErrorData>`).
//! - Query strings are URL-decoded and normalized (lowercased where required by legacy keys).
//! - View endpoints enforce `patients` as the only supported table filter target.
//! - JSON request bodies are limited to `JSON_BODY_LIMIT` for POST endpoints.
//!
//! ## Internal conventions
//! - Domain calls are executed through `ProcessTrackerFuncton` protocol construction.
//! - Repository responses are serialized to JSON and deserialized into strongly-typed entities.
//! - Failures are wrapped as `ErrorData` for domain-level consistency or `PluginEndpointError` for HTTP-layer validation errors.
use base64::{ Engine, engine::general_purpose };
use Common::{
    Database::{ UriExtensionQueryKey, UriQueryKey },
    Helper::Functions::create_recursive_pattern,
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
        ViewByProcessCore::{ ViewByPatient, ViewByProcess },
    },
    Interfaces::IData::IData,
};
use Infrastructure::Datasource::{
    NO_RECURSIVE_VALUE,
    NO_STEP_NEXT_RECURSIVE_VALUE,
    QueryType,
    RECURSIVE_VALUE,
    VerifiedTables,
    WriteToDBType,
};
use UseCases::{
    Interfaces::{ IPlugin::IPlugin },
    Plugin::{
        ApiContract::{
            PluginEndpointDescriptor,
            PluginEndpointError,
            PluginEndpointRequest,
            PluginEndpointResponse,
            PluginKind,
            PluginManifest,
        },
    },
    Protocol::ProcessTrackerFuncton,
};
use serde::{ Deserialize, de::DeserializeOwned };
use serde_json::Value;
use crate::ProcessTracker;

const JSON_BODY_LIMIT: u64 = 16 * 1024 * 1024;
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
            "get-process-list-by-id",
            "/getProcessListById",
            "Returns process templates or patient processes"
        ),
        get(
            "get-process-by-id",
            "/getProcessById",
            "Returns one process template or process instance"
        ),
        get("get-form-by-id", "/getFormById", "Returns one template or process form"),
        get("get-recursive-form-by-id", "/getRecursiveFormById", "Returns recursive child forms"),
        get("get-field-extension", "/getFieldExtension", "Returns dynamic field extension values"),
        get(
            "get-view-row-count",
            "/getViewByProcessIdRowCount",
            "Returns the process view row count"
        ),
        get("get-view", "/getViewByProcessId", "Returns the process-oriented patient view"),
        post("persist-process-template", "/persistProcessTemplate", "Persists a process template"),
        post("persist-process-form", "/persistProcessForm", "Persists a process form"),
        post(
            "persist-recursive-process-form",
            "/persistRecursiveProcessForm",
            "Persists a recursive process form"
        ),
        redirect("get-process-list-by-id-test", "/getProcessListByIdTest"),
        redirect("get-process-by-id-test", "/getProcessByIdTest"),
        redirect("get-form-by-id-test", "/getFormByIdTest"),
        redirect("get-recursive-form-by-id-test", "/getRecursiveFormByIdTest"),
        redirect("get-field-extension-test", "/getFieldExtensionTest"),
        redirect("get-view-row-count-test", "/getViewByProcessIdRowCountTest"),
        redirect("get-view-test", "/getViewByProcessIdTest")
    ];

    manifest
}

fn get(id: &str, path: &str, summary: &str) -> PluginEndpointDescriptor {
    PluginEndpointDescriptor::get(id, path).documented("Process tracking", summary)
}

fn post(id: &str, path: &str, summary: &str) -> PluginEndpointDescriptor {
    PluginEndpointDescriptor::post(id, path)
        .json_body(JSON_BODY_LIMIT)
        .documented("Process tracking", summary)
}

fn redirect(id: &str, path: &str) -> PluginEndpointDescriptor {
    PluginEndpointDescriptor::redirect(id, path).documented(
        "Process tracking examples",
        "Redirects an example query to the functional endpoint"
    )
}

pub(crate) fn handle(
    plugin: &mut ProcessTracker,
    request: PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-process-list-by-id" => get_process_list_by_id(plugin, &request),
        "get-process-by-id" => get_process_by_id(plugin, &request),
        "get-form-by-id" => get_form_by_id(plugin, &request),
        "get-recursive-form-by-id" => get_recursive_form_by_id(plugin, &request),
        "get-field-extension" => get_field_extension(plugin, &request),
        "get-view-row-count" => get_view_row_count(plugin, &request),
        "get-view" => get_view(plugin, &request),
        "persist-process-template" => persist_process_template(plugin, &request),
        "persist-process-form" => persist_process_form(plugin, &request),
        "persist-recursive-process-form" => persist_recursive_process_form(plugin, &request),
        "get-process-list-by-id-test" => example_redirect(&request, "getProcessListById"),
        "get-process-by-id-test" => example_redirect(&request, "getProcessById"),
        "get-form-by-id-test" => example_redirect(&request, "getFormById"),
        "get-recursive-form-by-id-test" => example_redirect(&request, "getRecursiveFormById"),
        "get-field-extension-test" => example_redirect(&request, "getFieldExtension"),
        "get-view-row-count-test" => example_redirect(&request, "getViewByProcessIdRowCount"),
        "get-view-test" => example_redirect(&request, "getViewByProcessId"),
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
    plugin: &mut ProcessTracker,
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
        parse_result::<Vec<Process>>(
            plugin,
            &request.principal.user_id,
            ProcessTrackerFuncton::GetTemplateProcessList,
            &format!("*;{include}"),
            "Failed to parse process template list"
        )
    } else {
        let patient_id = required_query(&query, UriQueryKey::PId, "Missing patient ID parameter")?;
        parse_result::<Vec<Process>>(
            plugin,
            &request.principal.user_id,
            ProcessTrackerFuncton::GetProcessListByPatientId,
            &patient_id,
            "Failed to parse process list"
        )
    };
    json_optional(result)
}

fn get_process_by_id(
    plugin: &mut ProcessTracker,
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
    let params = if is_template {
        format!("*;{}:{}:{}", id, include, QueryType::QueryFormListByProcessIdResultData)
    } else {
        format!("{};*:{}:{}", id, include, QueryType::QueryFormListByProcessIdResultData)
    };
    let result = parse_result::<Vec<Process>>(
        plugin,
        &request.principal.user_id,
        ProcessTrackerFuncton::GetFormListByProcessId,
        &params,
        "Failed to parse process"
    ).and_then(|values|
        values
            .into_iter()
            .next()
            .ok_or_else(|| error_data("Not found", id))
    );
    json_optional(result)
}

fn get_form_by_id(
    plugin: &mut ProcessTracker,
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
    let process_id = required_query(&query, UriQueryKey::PId, "Missing ID parameter")?;
    let form_id = required_query(&query, UriQueryKey::FId, "Missing form ID parameter")?;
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
    let recursion = create_recursive_pattern((
        if is_template { RECURSIVE_VALUE } else { NO_RECURSIVE_VALUE },
        NO_STEP_NEXT_RECURSIVE_VALUE,
    ));
    let params = if is_template {
        format!(
            "{};{};*;{};{}:{}:{}:{}",
            request.principal.user_id,
            recursion,
            process_id,
            form_id,
            include,
            QueryType::QueryFormListByProcessIdResultData,
            QueryType::QueryFieldListResultData
        )
    } else {
        format!(
            "{};{};{};*;{}:{}:{}:{}",
            request.principal.user_id,
            recursion,
            process_id,
            form_id,
            include,
            QueryType::QueryFormListByProcessIdResultData,
            QueryType::QueryFieldListResultData
        )
    };
    let result = parse_result::<Vec<Form>>(
        plugin,
        &request.principal.user_id,
        ProcessTrackerFuncton::GetFormFieldsByFormId,
        &params,
        "Failed to parse form"
    ).and_then(|values|
        values
            .into_iter()
            .next()
            .ok_or_else(|| error_data("Not found", form_id))
    );
    json_optional(result)
}

fn get_recursive_form_by_id(
    plugin: &mut ProcessTracker,
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query_lower(request) else {
        return PluginEndpointResponse::json(200, &Option::<Vec<Form>>::None);
    };
    let process_value_id = required_query(&query, UriQueryKey::PId, "Missing ID parameter")?;
    let form_id = required_query(&query, UriQueryKey::FId, "Missing form ID parameter")?;
    let parent_id = required_query(
        &query,
        UriQueryKey::PFvId,
        "Missing parent value Id parameter"
    )?;
    let child_id = optional_query(&query, UriQueryKey::CFvId).unwrap_or_else(|| "*".to_owned());
    let recursion = create_recursive_pattern((RECURSIVE_VALUE, NO_STEP_NEXT_RECURSIVE_VALUE));
    let params = format!(
        "{};{};{};*;{}:{}:{}:{}:{}:{}",
        request.principal.user_id,
        recursion,
        process_value_id,
        form_id,
        parent_id,
        child_id,
        false,
        QueryType::QueryFormListByProcessIdResultData,
        QueryType::QueryFieldListResultData
    );
    json_optional(
        parse_result::<Vec<Form>>(
            plugin,
            &request.principal.user_id,
            ProcessTrackerFuncton::GetRecursiveFormFieldsByFormId,
            &params,
            "Failed to parse recursive forms"
        )
    )
}

fn get_field_extension(
    plugin: &mut ProcessTracker,
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query_lower(request) else {
        return PluginEndpointResponse::json(200, &Option::<FieldExtensions>::None);
    };
    let form_id = required_query(
        &query,
        UriExtensionQueryKey::FormId,
        "Missing form id parameter"
    )?;
    let field_id = required_query(
        &query,
        UriExtensionQueryKey::FieldId,
        "Missing field id parameter"
    )?;
    let option_names = required_query(
        &query,
        UriExtensionQueryKey::OptionNames,
        "Missing option name parameter"
    )?;
    let form_value_id = optional_query(&query, UriExtensionQueryKey::FormValueId).unwrap_or_else(||
        "*".to_owned()
    );
    let params = format!(
        "{};{};{};{};{}:{}",
        request.principal.user_id,
        form_id,
        field_id,
        option_names,
        form_value_id,
        QueryType::QueryUniqueValuesOptionResultData
    );
    let result = parse_result::<Vec<FieldExtensions>>(
        plugin,
        &request.principal.user_id,
        ProcessTrackerFuncton::GetFieldExtension,
        &params,
        "Failed to parse field extension"
    ).and_then(|values|
        values
            .into_iter()
            .next()
            .ok_or_else(|| error_data("Not found", field_id))
    );
    json_optional(result)
}

fn get_view_row_count(
    plugin: &mut ProcessTracker,
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let query = business_query(request);
    if let Some(query) = query.as_deref() {
        validate_patient_table(query)?;
    }
    let filter = query
        .as_ref()
        .map(|value| format!(";{value}"))
        .unwrap_or_default();

    let params = format!(
        "{};{}{}",
        request.principal.user_id,
        QueryType::QueryProcessViewPivotTableCount,
        filter
    );

    let result = parse_result::<ResultData>(
        plugin,
        &request.principal.user_id,
        ProcessTrackerFuncton::GetViewByProcessIdRowCount,
        &params,
        "Failed to parse view row count result"
    ).map(|value| value.result.parse::<u32>().unwrap_or_default());
    json_optional(result)
}

fn get_view(
    plugin: &mut ProcessTracker,
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let query = business_query(request);
    if let Some(query) = query.as_deref() {
        validate_patient_table(query)?;
    }
    let filter = query
        .as_ref()
        .map(|value| format!(";{value}"))
        .unwrap_or_default();
    let params = format!(
        "{};{};{}{}",
        request.principal.user_id,
        QueryType::QueryProcessViewPivotColumns,
        QueryType::QueryProcessViewPivotTable,
        filter
    );
    let result = parse_result::<Vec<ViewByProcess>>(
        plugin,
        &request.principal.user_id,
        ProcessTrackerFuncton::GetViewByProcessId,
        &params,
        "Failed to parse view by process data"
    ).and_then(|values| {
        values
            .into_iter()
            .next()
            .map(|value| value.patientsByProcess)
            .ok_or_else(|| error_data("Not found", "empty process view"))
    });
    json_optional::<Vec<ViewByPatient>>(result)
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
    plugin: &mut ProcessTracker,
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
    persist_form(
        plugin,
        request,
        ProcessTrackerFuncton::PersistProcessForm,
        process.is_new,
        &process.process_value_id,
        &process.patient_id,
        &process.process_id,
        &process.process_form
    )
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

fn example_redirect(
    request: &PluginEndpointRequest,
    target: &str
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let test_params = request.raw_query
        .as_deref()
        .and_then(|raw| get_url_query_value_by_key(raw, "testparams"))
        .unwrap_or_default();
    let base = request.base_path.trim_end_matches('/');
    let location = format!("{base}/{target}?query={}", urlencoding::encode(&test_params));
    Ok(PluginEndpointResponse::redirect(location))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_exports_expected_routes_and_functions() {
        let manifest = manifest();
        assert!(manifest.functions.contains(&"GetProcessListByPatientId".to_owned()));
        assert!(manifest.endpoints.iter().any(|endpoint| endpoint.path == "/persistProcessForm"));
        assert!(
            manifest.endpoints.iter().any(|endpoint| endpoint.path == "/getProcessListByIdTest")
        );
    }
}
