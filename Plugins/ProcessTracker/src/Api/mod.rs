use base64::{ engine::general_purpose, Engine };
use form_urlencoded::parse as parse_form_urlencoded;
use crate::Entities::{ form::Form, process::Process, process_view::ViewByPatient };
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

#[derive(Debug, Copy, Clone)]
enum UriQueryKey {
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
enum UriExtensionQueryKey {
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
    ).with_description(
        "Provides access to process definitions, process instances, and their recursive forms and fields."
    );

    manifest.endpoints = vec![
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-tree-by-process-id", "/getTreeByProcessId")
            .authenticated_only()
            .documented(
                TITLE,
                "Returns one recursive process-template JSON object by process-definition ID",
                Some(
                    "Query: pid={processId}[&includeInactives=true/false]; includeInactives defaults to false"
                )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("pid")
                    .documented("Process-definition UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("includeInactives")
                    .documented(
                        "Include inactive process, form, field and relationship definitions"
                    )
                    .example("false")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-tree-by-process-value-id", "/getTreeByProcessValueId")
            .authenticated_only()
            .documented(
                TITLE,
                "Returns one process instance with process/form/field activation flags; instantiated child forms are recursively sorted newest first by created_at",
                Some("Query: pid={processValueId}")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("pid")
                    .documented("Process-value UUID")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-process-list-by-id", "/getProcessListById")
            .authenticated_only()
            .documented(
                TITLE,
                "Returns process templates or patient processes",
                Some("Query: template=(true/false)[&pid={patientId}][&includeInactives=true/false]")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("template")
                    .documented(
                        "Whether process templates or patient process instances are requested"
                    )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("pid")
                    .documented(
                        "Patient UUID; required when template=false, omitted for template=true"
                    )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("includeInactives")
                    .documented("Include inactive templates; used when template=true")
                    .example("false")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-process-by-id", "/getProcessById")
            .authenticated_only()
            .documented(
                TITLE,
                "Returns one process template or process instance",
                Some(
                    "Query: template=(true/false)&pid={processId/processValueId}[&includeInactives=true/false]"
                )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("template")
                    .documented(
                        "When true, indicates that the request is for a template; false selects a process instance"
                    )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("pid")
                    .documented("Process id or process value id UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("includeInactives")
                    .documented(
                        "Include inactive templates; used when template=true, defaults to false"
                    )
                    .example("false")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-form-by-id", "/getFormById")
            .template_scoped()
            .documented(
                TITLE,
                "Returns one template or process form",
                Some(
                    "Query: template=(true/false)&pid={processId/processValueId}&fid={formId}[&includeInactives=true/false]"
                )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("template")
                    .documented(
                        "When true, indicates that the request is for a template; false selects a process instance"
                    )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("pid")
                    .documented("Process id or process value id UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("fid")
                    .documented("Form UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("includeInactives")
                    .documented(
                        "Include inactive form/field definitions; used when template=true, defaults to false"
                    )
                    .example("false")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-recursive-form-by-id", "/getRecursiveFormById")
            .authenticated_only()
            .documented(
                TITLE,
                "Returns recursive child forms",
                Some(
                    "Query: pid={processValueId}&fid={formId}&pfvid={parentFormValueId}[&cfvid={childFormValueId}]"
                )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("pid")
                    .documented("Process-value UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("fid")
                    .documented("Form UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("pfvid")
                    .documented("Parent form value UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("cfvid")
                    .documented(
                        "Child form value UUID; omit to retrieve the matching child form values"
                    )
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-field-extension", "/getFieldExtension")
            .authenticated_only()
            .documented(
                TITLE,
                "Returns dynamic field extension values",
                Some(
                    "Query: formid={formId}&fieldid={fieldId}&optionnames={optionNames}[&formvalueid={formValueId}]"
                )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("formid")
                    .documented("Form UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("fieldid")
                    .documented("Field UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("optionnames")
                    .documented("Option name(s)")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("formvalueid")
                    .documented("Form-value UUID used to scope the extension values")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-view-row-count", "/getViewByProcessIdRowCount")
            .process_scoped()
            .documented(
                TITLE,
                "Returns the process view row count",
                Some(
                    "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"
                )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("table")
                    .documented("Table name")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("pid")
                    .documented("Process UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("filter")
                    .documented("Base64 encoded filter JSON")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-view", "/getViewByProcessId")
            .process_scoped()
            .documented(
                TITLE,
                "Returns the process-oriented patient view",
                Some(
                    "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>]"
                )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("table")
                    .documented("Table name")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("pid")
                    .documented("Process UUID")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("filter")
                    .documented("Base64 encoded filter JSON")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("export-dataset", "/exportDataset")
            .documented(
                TITLE,
                "Exports process datasets to files",
                Some("Query: path={directory}[&template={true/false}]")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("path")
                    .documented("Directory from where the data will be exported")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("template")
                    .documented("When true, exports a template; defaults to false")
                    .example("false")
            ),
        post(
            TITLE,
            "persist-process-template",
            "/persistProcessTemplate",
            "Persists a process template",
            None
        )
            .authenticated_only()
            .request_body_description(
                "A JSON array containing one or more process templates with their forms and fields"
            )
            .request_body_example(process_template_request_example()),
        post(TITLE, "persist-process-form", "/persistProcessForm", "Persists a process form", None)
            .request_body_description(
                "Process and patient identifiers together with the form values to persist"
            )
            .authenticated_only()
            .request_body_example(persist_process_form_request_example()),
        post(
            TITLE,
            "persist-recursive-process-form",
            "/persistRecursiveProcessForm",
            "Persists a recursive process form",
            None
        )
            .authenticated_only()
            .request_body_description(
                "Process and patient identifiers together with the recursive child form values to persist"
            )
            .request_body_example(persist_recursive_process_form_request_example()),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::post("import-dataset", "/importDataset")
            .documented(
                TITLE,
                "Imports process datasets to database",
                Some("Query: data={Base64-encoded dataset JSON}[&template={true/false}]")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required("data")
                    .documented("Base64-encoded dataset JSON")
                    .multiline()
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("template")
                    .documented("Import as a process template; defaults to false")
                    .example("false")
            )
    ];

    manifest
}

pub(crate) fn handle(
    request: PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-tree-by-process-id" => get_tree_by_process_id(&request),
        "get-tree-by-process-value-id" => get_tree_by_process_value_id(&request),
        "get-process-list-by-id" => get_process_list_by_id(&request),
        "get-process-by-id" => get_process_by_id(&request),
        "get-form-by-id" => get_form_by_id(&request),
        "get-recursive-form-by-id" => get_recursive_form_by_id(&request),
        "get-field-extension" => get_field_extension(&request),
        "get-view-row-count" => get_view_row_count(&request),
        "get-view" => get_view(&request),
        "export-dataset" => export_dataset(&request),
        "import-dataset" => import_dataset(&request),
        "persist-process-template" => persist_process_template(&request),
        "persist-process-form" => persist_process_form(&request),
        "persist-recursive-process-form" => persist_recursive_process_form(&request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}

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
fn business_query(request: &PluginEndpointRequest) -> Option<String> {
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

fn required_query(
    query: &str,
    key: impl ToString,
    message: &str
) -> Result<String, PluginEndpointError> {
    query_value(query, &key.to_string()).ok_or_else(|| {
        PluginEndpointError::bad_request("missing_query_parameter", message, key.to_string())
    })
}

fn optional_query(query: &str, key: impl ToString) -> Option<String> {
    query_value(query, &key.to_string())
}

fn required_bool(
    query: &str,
    key: impl ToString,
    missing: &str,
    invalid: &str
) -> Result<bool, PluginEndpointError> {
    let value = required_query(query, key, missing)?;
    parse_query_bool(&value, "invalid_query_parameter", invalid)
}

fn parse_query_bool(value: &str, code: &str, message: &str) -> Result<bool, PluginEndpointError> {
    if value.eq_ignore_ascii_case("true") {
        Ok(true)
    } else if value.eq_ignore_ascii_case("false") {
        Ok(false)
    } else {
        Err(PluginEndpointError::bad_request(code, message, value.to_owned()))
    }
}

fn optional_bool(
    query: &str,
    key: impl ToString,
    default: bool,
    invalid: &str
) -> Result<bool, PluginEndpointError> {
    let value = optional_query(query, key).unwrap_or_else(|| default.to_string());
    parse_query_bool(&value, "invalid_query_parameter", invalid)
}

fn validate_patient_table(query: &str) -> Result<(), PluginEndpointError> {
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

fn missing_query_error() -> PluginEndpointError {
    PluginEndpointError::bad_request(
        "missing_query_parameter",
        "Required endpoint query parameters are missing",
        "Provide the endpoint parameters directly; the legacy query=<parameters> wrapper is also accepted"
    )
}

fn operation_error(message: &str, details: impl Into<String>) -> PluginEndpointError {
    PluginEndpointError::internal("process_tracker_operation_failed", message, details)
}

fn json_result<T: serde::Serialize>(
    value: Result<T, PluginEndpointError>
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    PluginEndpointResponse::json(200, &value?)
}

fn require_single_process_template_tree(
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

fn require_single_process_value_tree(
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

fn get_tree_by_process_id(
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

fn get_tree_by_process_value_id(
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

fn parse_process_tree_query(query: &str) -> Result<(Uuid, bool), PluginEndpointError> {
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

fn parse_process_value_tree_query(query: &str) -> Result<Uuid, PluginEndpointError> {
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

fn get_process_list_by_id(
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

fn get_process_by_id(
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

fn parse_get_process_by_id_request(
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

fn get_form_by_id(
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

fn get_recursive_form_by_id(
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

fn get_field_extension(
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

fn get_view_row_count(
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

    let result = get_view_row_count_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetViewRowCountRequest { process_id, filter })
    ).map_err(|error| operation_error("Failed to load view row count", error.to_string()));
    json_result(result)
}

fn get_view(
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

    let result = get_process_view_with(
        &MolgenProcessSource,
        &request.principal.user_id,
        &(GetProcessViewRequest { process_id, filter })
    ).map_err(|error| {
        match error {
            GetProcessViewError::Source(details) =>
                operation_error("Failed to load view by process data", details),
        }
    });
    json_result::<Vec<ViewByPatient>>(result)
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
    let template = optional_query(&query, "template").unwrap_or_else(|| "false".to_owned());
    let template = parse_query_bool(
        &template,
        "invalid_template_flag",
        "Template flag must be true or false"
    )?;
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

fn import_dataset(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(
            PluginEndpointError::bad_request(
                "missing_import_query",
                "Import data is missing",
                "Expected data=<Base64-encoded dataset JSON>[&template=true/false]"
            )
        );
    };
    let request_data = required_query(&query, "data", "Missing import data parameter")?;

    let decoded_request_data = general_purpose::STANDARD
        .decode(request_data.trim())
        .map_err(|err| {
            PluginEndpointError::bad_request(
                "missing_import_query",
                "Import JSON is invalid",
                err.to_string()
            )
        })?;

    let data = String::from_utf8(decoded_request_data).map_err(|err| {
        PluginEndpointError::bad_request(
            "missing_import_query",
            "Byte vector of JSON is invalid",
            err.to_string()
        )
    })?;

    let dataset = serde_json
        ::from_str::<Value>(&data)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_import_data",
                "Dataset import payload is not valid JSON",
                error.to_string()
            )
        })?;

    if !dataset.is_object() || !dataset.get("process").map(Value::is_object).unwrap_or(false) {
        return Err(
            PluginEndpointError::bad_request(
                "invalid_import_data",
                "Dataset import payload is invalid",
                "Expected a JSON object containing process"
            )
        );
    }

    let template = optional_query(&query, "template").unwrap_or_else(|| "false".to_owned());
    let template = parse_query_bool(
        &template,
        "invalid_template_flag",
        "Template flag must be true or false"
    )?;

    let result = import_dataset_with(
        &MolgenDatasetImport,
        &request.principal.username,
        &(ImportDatasetRequest { data, template })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "dataset_import_failed",
            "Dataset import failed",
            error.to_string()
        )
    })?;
    PluginEndpointResponse::json(200, &result)
}

fn persist_process_template(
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

fn persist_recursive_process_form(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_template_tree_is_returned_as_one_json_object() {
        let process_id = Uuid::from_u128(1);
        let expected = json!({"process_id": process_id.to_string(), "forms": []});
        let result = require_single_process_template_tree(
            vec![expected.clone()],
            process_id
        ).expect("a process ID must resolve to one template object");
        assert_eq!(result, expected);
        assert!(result.is_object());
    }

    #[test]
    fn missing_process_template_is_reported_as_not_found() {
        let result = require_single_process_template_tree(Vec::new(), Uuid::from_u128(1));
        assert!(result.is_err());
    }

    #[test]
    fn process_value_tree_is_returned_as_one_json_object() {
        let process_value_id = Uuid::from_u128(2);
        let expected =
            json!({
            "process_value_id": process_value_id.to_string(),
            "current_step": 1,
            "forms": []
        });
        let result = require_single_process_value_tree(
            vec![expected.clone()],
            process_value_id
        ).expect("a process-value ID must resolve to one instance object");
        assert_eq!(result, expected);
        assert!(result.is_object());
    }

    #[test]
    fn missing_process_value_is_reported_as_not_found() {
        let result = require_single_process_value_tree(Vec::new(), Uuid::from_u128(2));
        assert!(result.is_err());
    }

    #[test]
    fn manifest_exports_expected_routes() {
        let manifest = manifest();
        assert_eq!(manifest.endpoints.len(), 14);
        assert!(
            manifest.endpoints
                .iter()
                .all(|endpoint|
                    endpoint.query_parameters.iter().all(|parameter| parameter.name != "query")
                ),
            "business query fields must be declared directly, not through a query wrapper"
        );
        assert!(manifest.endpoints.iter().any(|endpoint| endpoint.path == "/persistProcessForm"));

        let authenticated_only_paths = [
            "/getTreeByProcessId",
            "/getTreeByProcessValueId",
            "/getProcessListById",
            "/getProcessById",
            "/getRecursiveFormById",
            "/getFieldExtension",
            "/persistProcessTemplate",
            "/persistProcessForm",
            "/persistRecursiveProcessForm",
        ];
        for path in authenticated_only_paths {
            let endpoint = manifest.endpoints
                .iter()
                .find(|endpoint| endpoint.path == path)
                .unwrap_or_else(|| panic!("expected endpoint {path} is missing"));
            assert_eq!(
                endpoint.authorization,
                PluginContracts::ApiContract::PluginEndpointAuthorization::AuthenticatedOnly,
                "{path} must retain the former WhiteList behavior"
            );
        }

        for (path, expected_policy) in [
            (
                "/getFormById",
                PluginContracts::ApiContract::PluginEndpointAuthorization::TemplateScoped,
            ),
            (
                "/getViewByProcessIdRowCount",
                PluginContracts::ApiContract::PluginEndpointAuthorization::ProcessScoped,
            ),
            (
                "/getViewByProcessId",
                PluginContracts::ApiContract::PluginEndpointAuthorization::ProcessScoped,
            ),
            (
                "/exportDataset",
                PluginContracts::ApiContract::PluginEndpointAuthorization::PermissionChecked,
            ),
            (
                "/importDataset",
                PluginContracts::ApiContract::PluginEndpointAuthorization::PermissionChecked,
            ),
        ] {
            let endpoint = manifest.endpoints
                .iter()
                .find(|endpoint| endpoint.path == path)
                .unwrap_or_else(|| panic!("expected endpoint {path} is missing"));
            assert_eq!(endpoint.authorization, expected_policy, "unexpected policy for {path}");
        }

        let process_tree = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getTreeByProcessId")
            .expect("process-template tree endpoint is missing");
        assert_eq!(process_tree.id, "get-tree-by-process-id");
        assert_eq!(process_tree.query_parameters.len(), 2);
        assert_eq!(process_tree.query_parameters[0].name, "pid");
        assert_eq!(process_tree.query_parameters[1].name, "includeInactives");
        assert!(process_tree.query_parameters[0].required);
        assert!(!process_tree.query_parameters[1].required);
        assert_eq!(process_tree.query_parameters[1].example.as_deref(), Some("false"));

        let process_value_tree = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getTreeByProcessValueId")
            .expect("process-value tree endpoint is missing");
        assert_eq!(process_value_tree.id, "get-tree-by-process-value-id");
        assert_eq!(process_value_tree.query_parameters.len(), 1);
        assert_eq!(process_value_tree.query_parameters[0].name, "pid");
        assert!(process_value_tree.query_parameters[0].required);

        let process_list = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getProcessListById")
            .expect("process list endpoint is missing");
        assert_eq!(process_list.query_parameters.len(), 3);
        assert_eq!(process_list.query_parameters[0].name, "template");
        assert_eq!(process_list.query_parameters[1].name, "pid");
        assert_eq!(process_list.query_parameters[2].name, "includeInactives");
        assert!(process_list.query_parameters[0].required);
        assert!(!process_list.query_parameters[1].required);
        assert!(!process_list.query_parameters[2].required);

        let recursive_form = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getRecursiveFormById")
            .expect("recursive form endpoint is missing");
        assert!(
            recursive_form.query_parameters
                .iter()
                .any(|parameter| parameter.name == "cfvid" && !parameter.required)
        );

        let field_extension = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getFieldExtension")
            .expect("field extension endpoint is missing");
        assert!(
            field_extension.query_parameters
                .iter()
                .any(|parameter| parameter.name == "formvalueid" && !parameter.required)
        );

        let form_by_id = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getFormById")
            .expect("form endpoint is missing");
        assert!(
            form_by_id.query_parameters
                .iter()
                .any(|parameter| parameter.name == "includeInactives" && !parameter.required)
        );

        let export = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/exportDataset")
            .expect("dataset export endpoint is missing");
        assert!(
            export.query_parameters
                .iter()
                .any(|parameter| parameter.name == "template" && !parameter.required)
        );

        let import = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/importDataset")
            .expect("dataset import endpoint is missing");
        assert!(import.consumes.is_none(), "dataset import handler does not consume a body");
        assert!(import.max_body_bytes.is_none());
        assert!(
            import.query_parameters
                .iter()
                .any(|parameter| parameter.name == "data" && parameter.required)
        );
        assert!(
            import.query_parameters
                .iter()
                .any(|parameter| parameter.name == "template" && !parameter.required)
        );

        let process_view = manifest.endpoints
            .iter()
            .find(|endpoint| endpoint.path == "/getViewByProcessId")
            .expect("process view endpoint is missing");
        assert_eq!(process_view.query_parameters.len(), 3);
        assert!(process_view.query_parameters[0].required);
        assert!(process_view.query_parameters[1].required);
        assert!(!process_view.query_parameters[2].required);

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

#[cfg(test)]
mod business_query_contract_tests {
    use super::*;
    use PluginContracts::ApiContract::{ PluginHttpMethod, PluginPrincipal };

    fn request_with_query(raw_query: &str) -> PluginEndpointRequest {
        PluginEndpointRequest {
            request_id: None,
            endpoint_id: "get-process-list-by-id".to_owned(),
            method: PluginHttpMethod::Get,
            raw_path: "/getProcessListById".to_owned(),
            base_path: String::new(),
            raw_query: Some(raw_query.to_owned()),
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

    #[test]
    fn direct_query_parameters_are_parsed_as_declared() {
        let query = business_query(
            &request_with_query("template=false&pid=92817f75-5d2a-4664-8f66-ad150476e37b")
        ).expect("direct query parameters should be accepted");
        assert!(
            !required_bool(
                &query,
                UriQueryKey::Template,
                "template is required",
                "template must be boolean"
            ).unwrap()
        );
        assert_eq!(
            required_query(&query, UriQueryKey::PId, "pid is required").unwrap(),
            "92817f75-5d2a-4664-8f66-ad150476e37b"
        );
    }

    #[test]
    fn legacy_query_wrapper_remains_compatible() {
        let query = business_query(
            &request_with_query(
                "query=template%3Dfalse%26pid%3D92817f75-5d2a-4664-8f66-ad150476e37b"
            )
        ).expect("legacy query wrapper should be accepted");
        assert!(
            !required_bool(
                &query,
                UriQueryKey::Template,
                "template is required",
                "template must be boolean"
            ).unwrap()
        );
        assert_eq!(
            required_query(&query, UriQueryKey::PId, "pid is required").unwrap(),
            "92817f75-5d2a-4664-8f66-ad150476e37b"
        );
    }

    #[test]
    fn legacy_wrapper_keeps_compatibility_with_non_query_outer_parameter_names() {
        for raw_query in [
            "parameters=template%3Dfalse%26pid%3D92817f75-5d2a-4664-8f66-ad150476e37b",
            "testparams=template%3Dfalse%26pid%3D92817f75-5d2a-4664-8f66-ad150476e37b",
            "parameters=template=false&pid=92817f75-5d2a-4664-8f66-ad150476e37b",
        ] {
            let query = business_query(&request_with_query(raw_query)).expect(
                "legacy outer wrapper name should be accepted"
            );
            assert_eq!(
                required_query(&query, UriQueryKey::Template, "template is required").unwrap(),
                "false"
            );
            assert_eq!(
                required_query(&query, UriQueryKey::PId, "pid is required").unwrap(),
                "92817f75-5d2a-4664-8f66-ad150476e37b"
            );
        }
    }

    #[test]
    fn double_encoded_legacy_query_wrapper_remains_compatible() {
        let query = business_query(
            &request_with_query(
                "query=template%253Dfalse%2526pid%253D92817f75-5d2a-4664-8f66-ad150476e37b"
            )
        ).expect("double-encoded legacy query wrapper should be accepted");
        assert!(
            !required_bool(
                &query,
                UriQueryKey::Template,
                "template is required",
                "template must be boolean"
            ).unwrap()
        );
        assert_eq!(
            required_query(&query, UriQueryKey::PId, "pid is required").unwrap(),
            "92817f75-5d2a-4664-8f66-ad150476e37b"
        );
    }

    #[test]
    fn double_encoded_wrapper_is_merged_with_direct_parameters() {
        let query = business_query(
            &request_with_query(
                "query=template%253Dfalse%2526pid%253D92817f75-5d2a-4664-8f66-ad150476e37b&includeInactives=false"
            )
        ).expect("double-encoded wrapper and direct parameters should be accepted");
        assert!(
            !required_bool(
                &query,
                UriQueryKey::Template,
                "template is required",
                "template must be boolean"
            ).unwrap()
        );
        assert_eq!(
            required_query(&query, UriQueryKey::PId, "pid is required").unwrap(),
            "92817f75-5d2a-4664-8f66-ad150476e37b"
        );
        assert!(
            !optional_bool(
                &query,
                UriQueryKey::IncludeInactives,
                true,
                "includeInactives must be boolean"
            ).unwrap()
        );
    }

    #[test]
    fn legacy_wrapper_and_direct_parameters_are_merged() {
        let query = business_query(
            &request_with_query(
                "query=template%3Dfalse&pid=92817f75-5d2a-4664-8f66-ad150476e37b&includeInactives=false"
            )
        ).expect("mixed legacy and direct parameters should be accepted");

        assert!(
            !required_bool(
                &query,
                UriQueryKey::Template,
                "template is required",
                "template must be boolean"
            ).unwrap()
        );
        assert_eq!(
            required_query(&query, UriQueryKey::PId, "pid is required").unwrap(),
            "92817f75-5d2a-4664-8f66-ad150476e37b"
        );
        assert!(
            !optional_bool(
                &query,
                UriQueryKey::IncludeInactives,
                true,
                "includeInactives must be boolean"
            ).unwrap()
        );
    }

    #[test]
    fn unencoded_legacy_wrapper_with_direct_parameters_is_accepted() {
        let query = business_query(
            &request_with_query("query=template=false&pid=92817f75-5d2a-4664-8f66-ad150476e37b")
        ).expect("unencoded mixed wrapper should be accepted");

        assert!(
            !required_bool(
                &query,
                UriQueryKey::Template,
                "template is required",
                "template must be boolean"
            ).unwrap()
        );
        assert_eq!(
            required_query(&query, UriQueryKey::PId, "pid is required").unwrap(),
            "92817f75-5d2a-4664-8f66-ad150476e37b"
        );
    }

    #[test]
    fn query_parameter_values_keep_their_original_case_and_encoding_semantics() {
        let encoded_filter = "eyJOYW1lIjoiQ2FzZVNlbnNpdGl2ZSJ9";
        let query = business_query(
            &request_with_query(
                &format!("path=%2Ftmp%2FData%2FPatientExport&template=TRUE&filter={encoded_filter}")
            )
        ).expect("direct query parameters should be accepted");
        assert_eq!(
            required_query(&query, "path", "path is required").unwrap(),
            "/tmp/Data/PatientExport"
        );
        assert!(optional_bool(&query, "template", false, "template must be boolean").unwrap());
        let filter = required_query(&query, "filter", "filter is required").unwrap();
        assert_eq!(filter, encoded_filter, "Base64 values must retain their case");
        assert_eq!(
            general_purpose::STANDARD.decode(filter).unwrap(),
            br#"{"Name":"CaseSensitive"}"#
        );
    }

    #[test]
    fn legacy_wrapper_preserves_encoded_case_sensitive_values() {
        let query = business_query(
            &request_with_query(
                "query=path%3D%252Ftmp%252FData%252FPatientExport%26template%3DTRUE"
            )
        ).expect("legacy wrapper should be accepted");
        assert_eq!(
            required_query(&query, "path", "path is required").unwrap(),
            "/tmp/Data/PatientExport"
        );
        assert!(optional_bool(&query, "template", false, "template must be boolean").unwrap());
    }

    #[test]
    fn boolean_parameters_are_case_insensitive_without_changing_other_values() {
        assert!(parse_query_bool("TrUe", "invalid", "invalid boolean").unwrap());
        assert!(!parse_query_bool("FaLsE", "invalid", "invalid boolean").unwrap());
        assert!(parse_query_bool("yes", "invalid", "invalid boolean").is_err());
    }
}

#[cfg(test)]
mod process_tree_query_tests {
    use super::*;

    const ID: &str = "92817f75-5d2a-4664-8f66-ad150476e37b";

    #[test]
    fn process_tree_query_defaults_include_inactives_to_false() {
        let (parsed, include) = parse_process_tree_query(&format!("pid={ID}")).expect(
            "the process UUID should parse"
        );
        assert_eq!(parsed.to_string(), ID);
        assert!(!include);
    }

    #[test]
    fn process_tree_query_accepts_optional_include_inactives_in_either_order() {
        let (parsed, include) = parse_process_tree_query(
            &format!("pid={ID}&includeInactives=TRUE")
        ).expect("includeInactives=true should parse case-insensitively");
        assert_eq!(parsed.to_string(), ID);
        assert!(include);

        let (parsed, include) = parse_process_tree_query(
            &format!("includeInactives=false&pid={ID}")
        ).expect("parameters should be accepted regardless of order");
        assert_eq!(parsed.to_string(), ID);
        assert!(!include);
    }

    #[test]
    fn process_tree_query_rejects_unknown_or_duplicate_parameters() {
        for query in [
            format!("pid={ID}&unknown=true"),
            format!("pid={ID}&includeInactives=true&includeInactives=false"),
            format!("pid={ID}&pid={ID}"),
        ] {
            let error = parse_process_tree_query(&query).expect_err(
                "unknown and duplicate query parameters must be rejected"
            );
            assert_eq!(error.status, 400);
            assert_eq!(error.code, "invalid_query_parameter");
        }
    }

    #[test]
    fn process_tree_query_rejects_invalid_boolean_and_uuid_values() {
        let bool_error = parse_process_tree_query(
            &format!("pid={ID}&includeInactives=yes")
        ).expect_err("includeInactives must be a boolean");
        assert_eq!(bool_error.code, "invalid_query_parameter");

        let id_error = parse_process_tree_query("pid=not-a-uuid").expect_err(
            "process ID must be a UUID"
        );
        assert_eq!(id_error.code, "invalid_process_id");
    }

    #[test]
    fn process_value_tree_query_accepts_only_pid() {
        assert_eq!(parse_process_value_tree_query(&format!("pid={ID}")).unwrap().to_string(), ID);
        let include_error = parse_process_value_tree_query(
            &format!("pid={ID}&includeInactives=true")
        ).expect_err("includeInactives is not part of the process-value endpoint");
        assert_eq!(include_error.code, "invalid_query_parameter");

        let id_error = parse_process_value_tree_query("pid=not-a-uuid").expect_err(
            "process-value ID must be a UUID"
        );
        assert_eq!(id_error.code, "invalid_process_value_id");
    }
}

#[cfg(test)]
mod get_process_by_id_parity_tests {
    use super::*;

    const ID: &str = "11111111-1111-1111-1111-111111111111";

    #[test]
    fn get_process_by_id_template_excludes_inactives_by_default() {
        let (target, include) = parse_get_process_by_id_request(
            &format!("template=true&pid={ID}")
        ).expect("query should parse");

        assert!(
            matches!(
            target,
            ProcessFormTarget::Template { process_id }
                if process_id.to_string() == ID
        )
        );
        assert!(!include);
    }

    #[test]
    fn get_process_by_id_template_can_include_inactives() {
        let (target, include) = parse_get_process_by_id_request(
            &format!("template=true&pid={ID}&includeInactives=true")
        ).expect("query should parse");

        assert!(
            matches!(
            target,
            ProcessFormTarget::Template { process_id }
                if process_id.to_string() == ID
        )
        );
        assert!(include);
    }

    #[test]
    fn get_process_by_id_process_value_ignores_include_inactives() {
        // Parity with legacy FORMLISTBYPROCESSID: for a concrete process value
        // includeInactives=true must not activate inactive process/forms.
        let (target, include) = parse_get_process_by_id_request(
            &format!("template=false&pid={ID}&includeInactives=true")
        ).expect("query should parse");

        assert!(
            matches!(
            target,
            ProcessFormTarget::ProcessValue { process_value_id }
                if process_value_id.to_string() == ID
        )
        );
        assert!(!include);
    }
}

#[cfg(test)]
mod response_contract_tests {
    use super::*;
    use PluginContracts::ApiContract::{ PluginHttpMethod, PluginPrincipal };

    #[test]
    fn missing_query_is_a_bad_request_not_a_200_null_response() {
        let request = PluginEndpointRequest {
            request_id: None,
            endpoint_id: "get-process-list-by-id".to_owned(),
            method: PluginHttpMethod::Get,
            raw_path: "/getProcessListById".to_owned(),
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
        };

        let error = handle(request).expect_err("query is required");
        assert_eq!(error.status, 400);
        assert_eq!(error.code, "missing_query_parameter");
    }
}
