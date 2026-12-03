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
                "Expected path=<directory>[&template=true/false][&contractVersion=1]"
            )
        );
    };
    validate_dataset_transfer_version(&query)?;
    let path = required_query(
        &query,
        DATASET_EXPORT_PATH_QUERY_PARAMETER,
        "Missing export directory parameter"
    )?;
    let template = optional_query(&query, DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER).unwrap_or_else(
        || "false".to_owned()
    );
    let template = parse_query_bool(
        &template,
        "invalid_template_flag",
        "Template flag must be true or false"
    )?;
    let result = export_dataset_with(
        &MolgenProcessSource,
        &request.principal.username,
        &(ExportDatasetRequest { path, template })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "dataset_export_failed",
            "Dataset export failed",
            error.to_string()
        )
    })?;
    PluginEndpointResponse::json(200, &DatasetExportResponse(result))
}

pub(crate) fn import_dataset(
    request: &PluginEndpointRequest
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let Some(query) = business_query(request) else {
        return Err(
            PluginEndpointError::bad_request(
                "missing_import_query",
                "Import data is missing",
                "Expected data=<Base64-encoded dataset JSON>[&template=true/false][&contractVersion=1]"
            )
        );
    };
    validate_dataset_transfer_version(&query)?;
    let request_data = required_query(
        &query,
        DATASET_IMPORT_DATA_QUERY_PARAMETER,
        "Missing import data parameter"
    )?;

    let dataset = decode_import_dataset(&request_data).map_err(|error| {
        PluginEndpointError::bad_request(
            "invalid_import_data",
            "Dataset import payload is invalid",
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

    let template = optional_query(&query, DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER).unwrap_or_else(
        || "false".to_owned()
    );
    let template = parse_query_bool(
        &template,
        "invalid_template_flag",
        "Template flag must be true or false"
    )?;

    let result = import_dataset_with(
        &MolgenDatasetImport,
        &request.principal.username,
        &(ImportDatasetRequest { dataset, template })
    ).map_err(|error| {
        PluginEndpointError::internal(
            "dataset_import_failed",
            "Dataset import failed",
            error.to_string()
        )
    })?;
    PluginEndpointResponse::json(200, &DatasetImportResponse(result))
}
