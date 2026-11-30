//! Datasets endpoint handlers.
use super::super::*;
use super::super::common::*;

pub(crate) fn export_dataset(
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

pub(crate) fn import_dataset(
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
