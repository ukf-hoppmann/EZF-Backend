use VariantFilter::{
    Application::load::{ build_not_loaded_response, selection_warnings },
    Entities::SnvLoad::{
        AnalysisSelection,
        SnvLoadCommand,
        SnvLoadStatus,
        SnvLoadTicket,
        SnvLoadWarningCode,
    },
};
use uuid::Uuid;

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

    let warnings = selection_warnings(&command);

    assert_eq!(warnings.len(), 2);
    assert!(
        warnings
            .iter()
            .all(|warning| {
                warning.code == SnvLoadWarningCode::TemporaryAnalysisAutoSelection &&
                    warning.message.contains("analyses[0]")
            })
    );
    assert!(
        warnings
            .iter()
            .any(|warning| {
                warning.patient_id == patient_one && warning.analysis_id == Some(analysis_one)
            })
    );
    assert!(
        warnings
            .iter()
            .any(|warning| {
                warning.patient_id == patient_two && warning.analysis_id == Some(analysis_two)
            })
    );
}

#[test]
fn compatibility_plugin_type_remains_dynamically_downcastable() {
    use Common::Interfaces::IDynamic::IDynamic;

    let mut plugin = VariantFilter::VariantFilterPlugin::default();

    assert!(plugin.as_any().is::<VariantFilter::VariantFilter>());
    assert!(plugin.as_any_mut().is::<VariantFilter::VariantFilter>());
}
