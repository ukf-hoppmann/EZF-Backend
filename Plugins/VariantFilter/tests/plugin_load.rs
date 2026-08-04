use VariantFilter::Application::load::{
    AnalysisSelection,
    SnvLoadCommand,
    SnvLoadStatus,
    SnvLoadTicket,
    SnvLoadWarningCode,
};
use VariantFilter::Application::load::build_not_loaded_response;
use uuid::Uuid;

#[cfg(feature = "dynamic_plugin")]
fn result_payload(response: &dyn UseCases::Interfaces::IResponse::IResponse) -> String {
    assert!(response.hasRepository());
    let json = response.getRepository().to_json(true).unwrap();
    serde_json::from_str::<Entities::Data::Result::ResultData>(&json).unwrap().result
}

#[cfg(feature = "dynamic_plugin")]
fn begin_ticket(
    plugin: &mut Box<dyn UseCases::Interfaces::IPlugin::IPlugin>,
    session_key: &str,
    user_id: &str,
    patient_ids: &[Uuid]
) -> SnvLoadTicket {
    let begin = plugin.buildProtocol(
        VariantFilter::BEGIN_SNV_LOAD,
        &serde_json::json!({
            "session_key": session_key,
            "user_id": user_id,
            "patient_ids": patient_ids
        }).to_string()
    );
    plugin.domainSetup(None, &begin);
    let response = plugin.getDomain().apply(user_id).unwrap();
    serde_json::from_str(&result_payload(response.as_ref())).unwrap()
}

#[test]
fn no_analysis_response_is_descriptive_and_does_not_claim_a_load() {
    let patient_id = Uuid::from_u128(1);
    let command = SnvLoadCommand {
        ticket: SnvLoadTicket {
            session_key: "session-a".into(),
            user_id: "user-a".into(),
            patient_ids: vec![patient_id],
            load_id: Uuid::from_u128(100),
            attempt: 1,
        },
        raw_data: None,
        selections: vec![AnalysisSelection {
            patient_id,
            analysis_id: None,
        }],
    };

    let response = build_not_loaded_response(&command);

    assert_eq!(response.status, SnvLoadStatus::NotLoaded);
    assert!(response.load_id.is_none());
    assert!(response.generation.is_none());
    assert_eq!(response.warnings.len(), 1);
    assert_eq!(response.warnings[0].code, SnvLoadWarningCode::NoAnalysisFound);
    assert!(response.warnings[0].message.contains(&patient_id.to_string()));
    assert!(response.warnings[0].message.contains("bisherige Cache bleibt unverändert"));
}

#[test]
fn automatic_analysis_selection_is_visible_for_every_patient() {
    let patient_one = Uuid::from_u128(1);
    let patient_two = Uuid::from_u128(2);
    let analysis_one = Uuid::from_u128(11);
    let analysis_two = Uuid::from_u128(12);
    let command = SnvLoadCommand {
        ticket: SnvLoadTicket {
            session_key: "session-a".into(),
            user_id: "user-a".into(),
            patient_ids: vec![patient_one, patient_two],
            load_id: Uuid::from_u128(100),
            attempt: 1,
        },
        raw_data: Some(serde_json::json!({})),
        selections: vec![
            AnalysisSelection {
                patient_id: patient_one,
                analysis_id: Some(analysis_one),
            },
            AnalysisSelection {
                patient_id: patient_two,
                analysis_id: Some(analysis_two),
            }
        ],
    };

    let response = VariantFilter::Application::load::selection_warnings(&command);

    assert_eq!(response.len(), 2);
    assert!(
        response
            .iter()
            .all(|warning| {
                warning.code == SnvLoadWarningCode::TemporaryAnalysisAutoSelection &&
                    warning.message.contains("analyses[0]")
            })
    );
    assert!(
        response
            .iter()
            .any(|warning| {
                warning.patient_id == patient_one && warning.analysis_id == Some(analysis_one)
            })
    );
    assert!(
        response
            .iter()
            .any(|warning| {
                warning.patient_id == patient_two && warning.analysis_id == Some(analysis_two)
            })
    );
}

#[cfg(feature = "dynamic_plugin")]
#[test]
fn dynamic_plugin_exposes_begin_and_atomic_not_loaded_operations() {
    let patient_id = Uuid::from_u128(1);
    let mut plugin = VariantFilter::CreatePlugin();
    assert!(plugin.on_load());

    let ticket = begin_ticket(&mut plugin, "session-plugin-test", "user-a", &[patient_id]);

    let publish = plugin.buildProtocol(
        "PublishSnvLoad",
        &serde_json
            ::to_string(
                &(SnvLoadCommand {
                    ticket,
                    raw_data: None,
                    selections: vec![AnalysisSelection {
                        patient_id,
                        analysis_id: None,
                    }],
                })
            )
            .unwrap()
    );
    plugin.domainSetup(None, &publish);
    let response = plugin.getDomain().apply("user-a").unwrap();
    let response = serde_json
        ::from_str::<VariantFilter::Application::load::SnvLoadResponse>(
            &result_payload(response.as_ref())
        )
        .unwrap();

    assert_eq!(response.status, SnvLoadStatus::NotLoaded);
    assert!(response.load_id.is_none());
    assert!(response.generation.is_none());
    assert_eq!(response.warnings[0].code, SnvLoadWarningCode::NoAnalysisFound);
}

#[cfg(feature = "dynamic_plugin")]
#[test]
fn dynamic_plugin_supports_abort_clear_and_operation_clones() {
    let patient_id = Uuid::from_u128(2);
    let mut plugin = VariantFilter::CreatePlugin();
    assert_eq!(plugin.name(), "VariantFilter");
    assert!(!plugin.isLoaded());
    assert!(plugin.on_load());
    assert!(plugin.to_box().isLoaded());

    let begin = plugin.buildProtocol(
        VariantFilter::BEGIN_SNV_LOAD,
        &serde_json::json!({
            "session_key": "session-operation-test",
            "user_id": "user-b",
            "patient_ids": [patient_id]
        }).to_string()
    );
    plugin.domainSetup(None, &begin);
    let mut operation = plugin.getDomain().getOperation().unwrap();
    assert!(operation.getDatasource().is_none());
    let response = operation.apply("user-b").unwrap();
    let ticket: SnvLoadTicket = serde_json::from_str(&result_payload(response.as_ref())).unwrap();

    let abort = plugin.buildProtocol(
        VariantFilter::ABORT_SNV_LOAD,
        &serde_json::to_string(&ticket).unwrap()
    );
    plugin.domainSetup(None, &abort);
    let response = plugin.getDomain().apply("user-b").unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result_payload(response.as_ref())).unwrap()
            ["status"],
        "aborted"
    );

    let clear = plugin.buildProtocol(
        VariantFilter::CLEAR_SNV_CACHE,
        &serde_json::json!({
            "session_key": "session-operation-test"
        }).to_string()
    );
    plugin.domainSetup(None, &clear);
    let response = plugin.getDomain().apply("user-b").unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&result_payload(response.as_ref())).unwrap()
            ["status"],
        "cleared"
    );
    assert!(plugin.on_unload());
    assert!(!plugin.isLoaded());
}

#[cfg(feature = "dynamic_plugin")]
#[test]
fn dynamic_plugin_rejects_invalid_owners_patients_and_operations() {
    let patient_id = Uuid::from_u128(3);
    let mut plugin = VariantFilter::CreatePlugin();

    for patients in [Vec::<Uuid>::new(), vec![patient_id, patient_id]] {
        let protocol = plugin.buildProtocol(
            VariantFilter::BEGIN_SNV_LOAD,
            &serde_json::json!({
                "session_key": "session-invalid-test",
                "user_id": "user-c",
                "patient_ids": patients
            }).to_string()
        );
        plugin.domainSetup(None, &protocol);
        assert!(plugin.getDomain().apply("user-c").is_err());
    }

    let protocol = plugin.buildProtocol(
        VariantFilter::BEGIN_SNV_LOAD,
        &serde_json::json!({
            "session_key": "session-owner-test",
            "user_id": "user-c",
            "patient_ids": [patient_id]
        }).to_string()
    );
    plugin.domainSetup(None, &protocol);
    assert!(plugin.getDomain().apply("different-user").is_err());

    let ticket = begin_ticket(&mut plugin, "session-selection-test", "user-c", &[patient_id]);
    let protocol = plugin.buildProtocol(
        VariantFilter::PUBLISH_SNV_LOAD,
        &serde_json
            ::to_string(
                &(SnvLoadCommand {
                    ticket: ticket.clone(),
                    raw_data: None,
                    selections: vec![AnalysisSelection {
                        patient_id: Uuid::from_u128(999),
                        analysis_id: None,
                    }],
                })
            )
            .unwrap()
    );
    plugin.domainSetup(None, &protocol);
    assert!(plugin.getDomain().apply("user-c").is_err());

    let protocol = plugin.buildProtocol("UnsupportedSnvOperation", "{}");
    plugin.domainSetup(None, &protocol);
    assert!(plugin.getDomain().apply("user-c").is_err());

    let abort = plugin.buildProtocol(
        VariantFilter::ABORT_SNV_LOAD,
        &serde_json::to_string(&ticket).unwrap()
    );
    plugin.domainSetup(None, &abort);
    plugin.getDomain().apply("user-c").unwrap();

    use Common::Interfaces::IDynamic::IDynamic;
    let mut concrete = VariantFilter::VariantFilterPlugin::default();
    assert!(concrete.as_any().is::<VariantFilter::VariantFilterPlugin>());
    assert!(concrete.as_any_mut().is::<VariantFilter::VariantFilterPlugin>());
}
