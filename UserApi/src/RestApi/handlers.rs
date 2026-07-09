/// Handlers module for REST API endpoints.
///
/// This module provides HTTP request handlers for various backend operations including:
/// - Reading backend version information
/// - Retrieving patient and process data with optional filtering
/// - Managing forms (standard and recursive)
/// - Handling field extensions
/// - Persisting process templates, forms, and patient data
/// - Logging UI interactions
///
/// All handlers validate query parameters, apply security checks, and return standardized
/// JSON responses wrapped in `NetworkResponse` for error handling.
use std::process::Command;
use crate::ApiHelper::{
    ApiCalls::{
        getProcessListByTemplate,
        processGetFieldExtension,
        processGetFormByFormId,
        processGetPatientCount,
        processGetPatientList,
        processGetProcessById,
        processGetProcessListByPatientId,
        processGetRecursiveFormByFormId,
        processGetTemplateForm,
        processGetTemplateProcess,
        processGetViewByProcessId,
        processGetViewByProcessIdRowCount,
        processImporter,
        processPersistPatient,
        processPersistProcessForm,
        processPersistRecursiveProcessForm,
    },
    EntityWrapper::{
        WrapupPatient::WrapupPatient,
        WrapupProcess::WrapupProcess,
        WrapupRecursiveProcess::WrapupRecursiveProcess,
    },
    RequestGuards::NetworkResponse::NetworkResponse,
};
use Common::{
    Database::{ UriExtensionQueryKey, UriQueryKey },
    Helper::Functions::{ create_recursive_pattern, getHomeDir, to_static_str },
    Logging::Logger::Log,
};
use Entities::Data::{
    Error::ErrorData,
    FieldExtensions::FieldExtensions,
    FormCore::Form,
    PatientCore::PatientCore,
    ProcessCore::Process,
    ViewByProcessCore::ViewByPatient,
};
use Infrastructure::{
    Datasource::{ NO_RECURSIVE_VALUE, NO_STEP_NEXT_RECURSIVE_VALUE, RECURSIVE_VALUE },
    MainSetup::MainConfigFactory,
};
use rocket::serde::json::Json;
use super::{ query, response };
use crate::RestApi::LogFromUx;

fn log_query(message: &str, query: &str) {
    Log::Dump(
        to_static_str(message.to_string()),
        Common::Logging::LogConstants::LOGGERDEF,
        log::LevelFilter::Debug,
        &[query]
    );
}

pub(crate) fn read_backend_version() -> Result<String, NetworkResponse> {
    let main_config = MainConfigFactory::getConfig();
    let backend_service = format!("{}{}BackendSrv", getHomeDir(), main_config.servicelocation);

    let output = Command::new(backend_service)
        .arg("-V")
        .output()
        .map_err(|e| {
            NetworkResponse::BadRequest(format!("Failed to execute backend service: {}", e))
        })?;

    String::from_utf8(output.stdout).map_err(|e| {
        NetworkResponse::BadRequest(format!("Backend version output is not valid UTF-8: {}", e))
    })
}

pub(crate) fn get_table_row_count(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<u32>>, NetworkResponse> {
    if let Some(query_text) = query_value.as_ref() {
        query::table_validation(query_text)?;
        log_query("Table row count parameter setting: {}", query_text);
    }

    Ok(response::json_optional(processGetPatientCount(user_ident, query_value.as_ref())))
}

pub(crate) fn get_patient_list(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<Vec<PatientCore>>>, NetworkResponse> {
    if let Some(query_text) = query_value.as_ref() {
        query::table_validation(query_text)?;
        log_query("Patient list parameter setting: {}", query_text);
    }

    Ok(response::json_optional(processGetPatientList(user_ident, query_value.as_ref())))
}

pub(crate) fn get_process_list_by_id(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<Vec<Process>>>, NetworkResponse> {
    let Some(filter) = query_value else {
        return Ok(Json(None));
    };

    log_query("Process list parameter setting: {}", &filter);
    let uri = query::lower_query(&filter);

    let is_template = query::required_bool_query_value(
        &uri,
        UriQueryKey::Template,
        "Missing template flag parameter",
        "Wrong template flag value"
    )?;

    let result = if is_template {
        let include_inactives = query::optional_bool_query_value(
            &uri,
            UriQueryKey::IncludeInactives,
            query::DEFAULT_INCLUDE_INACTIVES,
            "Wrong include inactives flag value"
        )?;
        getProcessListByTemplate(user_ident, include_inactives)
    } else {
        let patient_id = query::required_query_value(
            &uri,
            UriQueryKey::PId,
            "Missing patient ID parameter"
        )?;
        processGetProcessListByPatientId(user_ident, &patient_id)
    };

    Ok(response::json_optional(result))
}

pub(crate) fn get_process_by_id(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<Process>>, NetworkResponse> {
    let Some(filter) = query_value else {
        return Ok(Json(None));
    };

    log_query("Process parameter setting: {}", &filter);
    let uri = query::lower_query(&filter);

    let is_template = query::required_bool_query_value(
        &uri,
        UriQueryKey::Template,
        "Missing template flag parameter",
        "Wrong template flag value"
    )?;

    let id = query::required_query_value(&uri, UriQueryKey::PId, "Missing ID parameter")?;

    let result = if is_template {
        let include_inactives = query::optional_bool_query_value(
            &uri,
            UriQueryKey::IncludeInactives,
            query::DEFAULT_INCLUDE_INACTIVES,
            "Wrong include inactives flag value"
        )?;
        processGetTemplateProcess(user_ident, &id, include_inactives)
    } else {
        processGetProcessById(user_ident, &id, false)
    };

    Ok(response::json_optional(result))
}

pub(crate) fn get_form_by_id(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<Form>>, NetworkResponse> {
    let Some(filter) = query_value else {
        return Ok(Json(None));
    };

    log_query("Form parameter setting: {}", &filter);
    let uri = query::lower_query(&filter);

    let is_template = query::required_bool_query_value(
        &uri,
        UriQueryKey::Template,
        "Missing template flag parameter",
        "Wrong template flag value"
    )?;

    let id = query::required_query_value(&uri, UriQueryKey::PId, "Missing ID parameter")?;
    let form_id = query::required_query_value(&uri, UriQueryKey::FId, "Missing form ID parameter")?;

    let result = if is_template {
        let include_inactives = query::optional_bool_query_value(
            &uri,
            UriQueryKey::IncludeInactives,
            query::DEFAULT_INCLUDE_INACTIVES,
            "Wrong include inactives flag value"
        )?;
        let recursive_pattern = create_recursive_pattern((
            RECURSIVE_VALUE,
            NO_STEP_NEXT_RECURSIVE_VALUE,
        ));
        processGetTemplateForm(user_ident, &id, &form_id, include_inactives, &recursive_pattern)
    } else {
        let recursive_pattern = create_recursive_pattern((
            NO_RECURSIVE_VALUE,
            NO_STEP_NEXT_RECURSIVE_VALUE,
        ));
        processGetFormByFormId(user_ident, &id, &form_id, false, &recursive_pattern)
    };

    Ok(response::json_optional(result))
}

pub(crate) fn get_recursive_form_by_id(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<Vec<Form>>>, NetworkResponse> {
    let Some(filter) = query_value else {
        return Ok(Json(None));
    };

    log_query("Form parameter setting: {}", &filter);
    let uri = query::lower_query(&filter);

    let id = query::required_query_value(&uri, UriQueryKey::PId, "Missing ID parameter")?;
    let form_id = query::required_query_value(&uri, UriQueryKey::FId, "Missing form ID parameter")?;
    let parent_form_value_id = query::required_query_value(
        &uri,
        UriQueryKey::PFvId,
        "Missing parent value Id parameter"
    )?;
    let child_form_value_id = query
        ::optional_query_value(&uri, UriQueryKey::CFvId)
        .unwrap_or_else(|| "*".to_string());

    let recursive_pattern = create_recursive_pattern((
        RECURSIVE_VALUE,
        NO_STEP_NEXT_RECURSIVE_VALUE,
    ));

    Ok(
        response::json_optional(
            processGetRecursiveFormByFormId(
                user_ident,
                &id,
                &form_id,
                &parent_form_value_id,
                &child_form_value_id,
                false,
                &recursive_pattern
            )
        )
    )
}

pub(crate) fn get_field_extension(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<FieldExtensions>>, NetworkResponse> {
    let Some(filter) = query_value else {
        return Ok(Json(None));
    };

    log_query("Field extension parameter setting: {}", &filter);
    let uri = query::lower_query(&filter);

    let form_id = query::required_extension_value(
        &uri,
        UriExtensionQueryKey::FormId,
        "Missing form id parameter"
    )?;
    let field_id = query::required_extension_value(
        &uri,
        UriExtensionQueryKey::FieldId,
        "Missing field id parameter"
    )?;
    let option_names = query::required_extension_value(
        &uri,
        UriExtensionQueryKey::OptionNames,
        "Missing option name parameter"
    )?;
    let value = query::optional_extension_value_preserve_case(&filter, UriExtensionQueryKey::Value);
    let process_value_id = query::optional_extension_value(
        &uri,
        UriExtensionQueryKey::ProcessValueId
    );

    Ok(
        response::json_optional(
            processGetFieldExtension(
                user_ident,
                &form_id,
                &field_id,
                &option_names,
                value.as_ref(),
                process_value_id.as_ref()
            )
        )
    )
}

pub(crate) fn get_view_by_process_id_row_count(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<u32>>, NetworkResponse> {
    if let Some(query_text) = query_value.as_ref() {
        query::table_validation(query_text)?;
        log_query("Table row count parameter setting: {}", query_text);
    }

    Ok(response::json_optional(processGetViewByProcessIdRowCount(user_ident, query_value.as_ref())))
}

pub(crate) fn get_view_by_process_id(
    user_ident: &str,
    query_value: Option<String>
) -> Result<Json<Option<Vec<ViewByPatient>>>, NetworkResponse> {
    if let Some(query_text) = query_value.as_ref() {
        query::table_validation(query_text)?;
        log_query("Form parameter setting: {}", query_text);
    }

    Ok(response::json_optional(processGetViewByProcessId(user_ident, query_value.as_ref())))
}

fn import_template_error(error: serde_json::Error) -> ErrorData {
    ErrorData::new(
        &format!(
            "{} on {}.",
            "Failed to load file into database",
            chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S UTC")
        ),
        Some(&error.to_string())
    )
}

pub(crate) fn persist_process_template(
    user_ident: &str,
    template: Json<serde_json::Value>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let result = match serde_json::from_str(&template.to_string()) {
        Ok(value) => processImporter(user_ident, &value, true),
        Err(error) => Some(import_template_error(error)),
    };

    Ok(Json(result))
}

pub(crate) fn persist_process_form(
    user_ident: &str,
    process: Json<WrapupProcess>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let data = process.into_inner();
    let result = processPersistProcessForm(
        user_ident,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        &data.processForm
    );

    Ok(response::persist_error(result))
}

pub(crate) fn persist_recursive_process_form(
    user_ident: &str,
    process: Json<WrapupRecursiveProcess>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let data = process.into_inner();
    let result = processPersistRecursiveProcessForm(
        user_ident,
        data.isNew,
        &data.processValueId,
        &data.patientId,
        &data.processId,
        &data.childForm
    );

    Ok(response::persist_error(result))
}

pub(crate) fn persist_patient(
    user_ident: &str,
    patient: Json<WrapupPatient>
) -> Result<Json<Option<ErrorData>>, NetworkResponse> {
    let data = patient.into_inner();
    let result = processPersistPatient(user_ident, data.isNew, data.patient);

    Ok(response::persist_error(result))
}

fn resolve_log_level(log_level: &str) -> Option<log::LevelFilter> {
    match Log::GetLevel(&log_level.to_lowercase()) {
        Some(log::LevelFilter::Off) | None => None,
        Some(level) => Some(level),
    }
}

fn log_invalid_level(log_level: &str) {
    Log::Dump(
        "{}",
        Common::Logging::LogConstants::USERINTERFACELOGGERDEF,
        log::LevelFilter::Error,
        &[&format!("Wrong log level: {}", log_level)]
    );
}

fn log_ux_part(level: log::LevelFilter, label: &str, value: &str, user_prefix: Option<&str>) {
    let message = match user_prefix {
        Some(prefix) =>
            format!(
                "\x1b[34mUX interaction by user\x1b[0m {} - {}: \x1b[33m{}\x1b[0m",
                prefix,
                label,
                value
            ),
        None => format!("{}: \x1b[33m{}\x1b[0m", label, value),
    };

    Log::Dump("{}", Common::Logging::LogConstants::USERINTERFACELOGGERDEF, level, &[&message]);
}

pub(crate) fn persist_log_from_ui(
    message: Json<LogFromUx>,
    user_prefix: Option<String>
) -> Result<(), NetworkResponse> {
    let log_objects = message.into_inner();

    let Some(level) = resolve_log_level(&log_objects.logLevel) else {
        log_invalid_level(&log_objects.logLevel);
        return Ok(());
    };

    if let Some(action) = log_objects.action.as_ref() {
        log_ux_part(level, "Action", action, user_prefix.as_deref());
    }
    if let Some(element) = log_objects.element.as_ref() {
        log_ux_part(level, "Element", element, user_prefix.as_deref());
    }
    if let Some(message) = log_objects.message.as_ref() {
        log_ux_part(level, "Message", message, user_prefix.as_deref());
    }
    if let Some(log_object) = log_objects.logObject.as_ref() {
        log_ux_part(level, "Object", &log_object.to_string(), user_prefix.as_deref());
    }

    Ok(())
}
