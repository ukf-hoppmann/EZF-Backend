//! ProcessTracker endpoint manifest and published request examples.
use super::*;

const TITLE: &str = "Process tracking";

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

fn set_process_value_active_state_request_example() -> Value {
    json!({
        "process_value_id": "44444444-4444-4444-4444-444444444444",
        "active": true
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

pub(super) fn manifest() -> PluginManifest {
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
                    "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>][&includeInactives=true/false]"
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
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("includeInactives")
                    .documented(
                        "Include all active process values and the newest inactive process value per patient; defaults to false"
                    )
                    .example("false")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get("get-view", "/getViewByProcessId")
            .process_scoped()
            .documented(
                TITLE,
                "Returns the process-oriented patient view",
                Some(
                    "Query: table={tablename}&pid={processId}[&filter=<base64 encoded filter JSON>][&includeInactives=true/false]"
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
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional("includeInactives")
                    .documented(
                        "Include all active process values and the newest inactive process value per patient; defaults to false"
                    )
                    .example("false")
            ),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::get(DATASET_EXPORT_ENDPOINT_ID, DATASET_EXPORT_PATH)
            .documented(
                TITLE,
                "Exports process datasets to files",
                Some("Query: path={directory}[&template={true/false}][&contractVersion=1]")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required(DATASET_EXPORT_PATH_QUERY_PARAMETER)
                    .documented("Directory from where the data will be exported")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional(DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER)
                    .documented("When true, exports a template; defaults to false")
                    .example("false")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional(DATASET_TRANSFER_CONTRACT_VERSION_QUERY_PARAMETER)
                    .documented(
                        "Dataset transfer contract version; omitted legacy callers use version 1"
                    )
                    .example("1")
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
        post(
            TITLE,
            "set-process-value-active-state",
            "/setProcessValueActiveState",
            "Activates or deactivates one process-value record; activation selects the newest inactive record in the process scope resolved from process_value_id",
            None
        )
            .authenticated_only()
            .request_body_description(
                "A process_value_id and the desired active state. The response returns the process_value_id that was actually activated."
            )
            .request_body_example(set_process_value_active_state_request_example()),
        PluginContracts::ApiContract::PluginEndpointDescriptor
            ::post(DATASET_IMPORT_ENDPOINT_ID, DATASET_IMPORT_PATH)
            .documented(
                TITLE,
                "Imports process datasets to database",
                Some(
                    "Query: data={Base64-encoded dataset JSON}[&template={true/false}][&contractVersion=1]"
                )
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::required(DATASET_IMPORT_DATA_QUERY_PARAMETER)
                    .documented("Base64-encoded dataset JSON")
                    .multiline()
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional(DATASET_TRANSFER_TEMPLATE_QUERY_PARAMETER)
                    .documented("Import as a process template; defaults to false")
                    .example("false")
            )
            .query_parameter(
                PluginContracts::ApiContract::PluginQueryParameterDescriptor
                    ::optional(DATASET_TRANSFER_CONTRACT_VERSION_QUERY_PARAMETER)
                    .documented(
                        "Dataset transfer contract version; omitted legacy callers use version 1"
                    )
                    .example("1")
            )
    ];

    manifest
}
