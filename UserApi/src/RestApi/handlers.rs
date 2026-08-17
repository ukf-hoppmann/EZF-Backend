//! REST API handler utilities for patient-related operations and UX logging.
//!
//! This module provides helper functions used by route handlers to:
//! - Read backend service metadata (version string).
//! - Validate and process patient table queries.
//! - Fetch patient row counts and patient lists.
//! - Persist patient changes.
//! - Persist structured UI-originated logs with validated log levels.
//!
//! # Behavior Overview
//!
//! - Query-based endpoints validate incoming query strings before forwarding
//!   them to API processing functions.
//! - API processing results are wrapped into JSON response helpers for
//!   consistent network responses.
//! - Invalid UI log levels are reported to the UI logger and ignored without
//!   failing the request.
//! - UI log entries can include optional parts (`action`, `element`, `message`,
//!   and `logObject`) and an optional user prefix to identify the source user.
//!
//! # Error Handling
//!
//! - Backend version retrieval returns a `BadRequest`-style network response if:
//!   - the backend process cannot be executed, or
//!   - the process output is not valid UTF-8.
//! - Query validation failures are surfaced through `NetworkResponse` errors.
//! - Persisting UI logs is intentionally non-failing for invalid log levels
//!   (returns `Ok(())` after logging an error).
use std::process::Command;
use crate::ApiHelper::{
    ApiCalls::{ processGetPatientCount, processGetPatientList, processPersistPatient },
    EntityWrapper::WrapupPatient::WrapupPatient,
    RequestGuards::NetworkResponse::NetworkResponse,
};
use Common::{ Helper::Functions::getHomeDir, Logging::Logger::Log };
use Entities::Data::{ Error::ErrorData, PatientCore::PatientCore };
use Infrastructure::MainSetup::MainConfigFactory;
use rocket::serde::json::Json;
use super::{ query, response };
use crate::RestApi::LogFromUx;

fn log_query(message: &str, query: &str) {
    Log::Dump(message, Common::Logging::LogConstants::LOGGERDEF, log::LevelFilter::Debug, &[query]);
}

pub(crate) fn read_backend_version() -> Result<String, NetworkResponse> {
    let main_config = MainConfigFactory::get_config();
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
