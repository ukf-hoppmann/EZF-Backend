//! Contract and behavior tests for the ProcessTracker API adapter.
use super::*;
use super::common::*;
use super::handlers::trees::*;
use super::handlers::persistence::*;

#[test]
fn process_template_tree_is_returned_as_one_json_object() {
    let process_id = Uuid::from_u128(1);
    let expected = json!({"process_id": process_id.to_string(), "forms": []});
    let result = require_single_process_template_tree(vec![expected.clone()], process_id).expect(
        "a process ID must resolve to one template object"
    );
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
    let result = require_single_process_value_tree(vec![expected.clone()], process_value_id).expect(
        "a process-value ID must resolve to one instance object"
    );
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
    assert_eq!(manifest.endpoints.len(), 15);
    assert!(
        manifest.endpoints
            .iter()
            .all(|endpoint|
                endpoint.query_parameters.iter().all(|parameter| parameter.name != "query")
            ),
        "business query fields must be declared directly, not through a query wrapper"
    );
    assert!(manifest.endpoints.iter().any(|endpoint| endpoint.path == "/persistProcessForm"));
    assert!(
        manifest.endpoints.iter().any(|endpoint| endpoint.path == "/setProcessValueActiveState")
    );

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
        "/setProcessValueActiveState",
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
        ("/getFormById", PluginContracts::ApiContract::PluginEndpointAuthorization::TemplateScoped),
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
    assert!(
        export.query_parameters
            .iter()
            .any(|parameter| parameter.name == "contractVersion" && !parameter.required)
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
    assert!(
        import.query_parameters
            .iter()
            .any(|parameter| parameter.name == "contractVersion" && !parameter.required)
    );

    let process_view = manifest.endpoints
        .iter()
        .find(|endpoint| endpoint.path == "/getViewByProcessId")
        .expect("process view endpoint is missing");
    assert_eq!(process_view.query_parameters.len(), 4);
    assert_eq!(process_view.query_parameters[3].name, "includeInactives");
    assert!(process_view.query_parameters[0].required);
    assert!(process_view.query_parameters[1].required);
    assert!(!process_view.query_parameters[2].required);
    assert!(!process_view.query_parameters[3].required);
    assert_eq!(process_view.query_parameters[3].example.as_deref(), Some("false"));

    let process_view_row_count = manifest.endpoints
        .iter()
        .find(|endpoint| endpoint.path == "/getViewByProcessIdRowCount")
        .expect("process-view row-count endpoint is missing");
    assert_eq!(process_view_row_count.query_parameters.len(), 4);
    assert_eq!(process_view_row_count.query_parameters[3].name, "includeInactives");
    assert!(!process_view_row_count.query_parameters[3].required);
    assert_eq!(process_view_row_count.query_parameters[3].example.as_deref(), Some("false"));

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
    use handlers::processes::*;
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
