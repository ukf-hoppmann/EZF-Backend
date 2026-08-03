use Entities::Data::SnvLoad::{
    AnalysisSelection, SnvCacheResponse, SnvLoadCommand, SnvLoadReadResult, SnvLoadResponse,
    SnvLoadStatus, SnvLoadTicket, SnvLoadWarningCode,
};
use UserApi::{
    ApiHelper::SnvLoad::{SnvLoadLifecycle, SnvLoadSource, load_snvs_with, session_cache_key},
    RestApi::SnvLoad::SnvLoadRequest,
};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use uuid::Uuid;

struct Source {
    result: Result<SnvLoadReadResult, String>,
}

impl SnvLoadSource for Source {
    fn load(&self, _user_id: &str, _patient_ids: &[Uuid]) -> Result<SnvLoadReadResult, String> {
        self.result.clone()
    }
}

struct Lifecycle {
    publish_called: AtomicBool,
    abort_called: AtomicBool,
    published: Mutex<Option<SnvLoadCommand>>,
    response: SnvLoadResponse,
}

impl Lifecycle {
    fn new(response: SnvLoadResponse) -> Self {
        Self {
            publish_called: AtomicBool::new(false),
            abort_called: AtomicBool::new(false),
            published: Mutex::new(None),
            response,
        }
    }
}

impl SnvLoadLifecycle for Lifecycle {
    fn begin(
        &self,
        session_key: &str,
        user_id: &str,
        patient_ids: &[Uuid],
    ) -> Result<SnvLoadTicket, String> {
        Ok(SnvLoadTicket {
            session_key: session_key.to_owned(),
            user_id: user_id.to_owned(),
            patient_ids: patient_ids.to_vec(),
            load_id: Uuid::from_u128(100),
            attempt: 1,
        })
    }

    fn publish(&self, command: SnvLoadCommand) -> Result<SnvLoadResponse, String> {
        self.publish_called.store(true, Ordering::SeqCst);
        *self.published.lock().unwrap() = Some(command);
        Ok(self.response.clone())
    }

    fn abort(&self, _ticket: &SnvLoadTicket) -> Result<(), String> {
        self.abort_called.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn clear(&self, _session_key: &str) -> Result<(), String> {
        Ok(())
    }
}

fn empty_response(status: SnvLoadStatus) -> SnvLoadResponse {
    SnvLoadResponse {
        status,
        load_id: None,
        generation: None,
        patients: Vec::new(),
        variant_count: 0,
        annotation_names: Vec::new(),
        cache_size_bytes: None,
        duration_ms: 999_999,
        warnings: Vec::new(),
    }
}

#[test]
fn request_accepts_multiple_distinct_patients() {
    let request = SnvLoadRequest {
        patient_ids: vec![Uuid::from_u128(1), Uuid::from_u128(2)],
    };

    assert_eq!(request.validate().unwrap(), request.patient_ids);
}

#[test]
fn request_rejects_empty_and_duplicate_patient_lists() {
    assert!(
        SnvLoadRequest {
            patient_ids: vec![]
        }
        .validate()
        .is_err()
    );
    assert!(
        SnvLoadRequest {
            patient_ids: vec![Uuid::from_u128(1), Uuid::from_u128(1)],
        }
        .validate()
        .is_err()
    );
}

#[test]
fn missing_analysis_returns_not_loaded_and_aborts_without_publication() {
    let patient_one = Uuid::from_u128(1);
    let patient_two = Uuid::from_u128(2);
    let lifecycle = Lifecycle::new(empty_response(SnvLoadStatus::Loaded));
    let source = Source {
        result: Ok(SnvLoadReadResult {
            raw_data: None,
            selections: vec![
                AnalysisSelection {
                    patient_id: patient_one,
                    analysis_id: Some(Uuid::from_u128(11)),
                },
                AnalysisSelection {
                    patient_id: patient_two,
                    analysis_id: None,
                },
            ],
        }),
    };

    let response = load_snvs_with(
        &source,
        &lifecycle,
        "session-a",
        "user-a",
        &[patient_one, patient_two],
    )
    .unwrap();

    assert!(!lifecycle.publish_called.load(Ordering::SeqCst));
    assert!(lifecycle.abort_called.load(Ordering::SeqCst));
    assert_eq!(response.status, SnvLoadStatus::NotLoaded);
    assert!(response.load_id.is_none());
    assert!(response.generation.is_none());
    assert_eq!(response.warnings.len(), 1);
    assert_eq!(
        response.warnings[0].code,
        SnvLoadWarningCode::NoAnalysisFound
    );
    assert!(
        response.warnings[0]
            .message
            .contains("gesamte Load wurde nicht ausgeführt")
    );
    assert!(
        response.warnings[0]
            .message
            .contains("bisherige Cache bleibt unverändert")
    );
}

#[test]
fn complete_selection_is_published_with_the_ticket_from_begin() {
    let patient_id = Uuid::from_u128(1);
    let mut loaded = empty_response(SnvLoadStatus::Loaded);
    loaded.load_id = Some(Uuid::from_u128(100));
    loaded.generation = Some(1);
    let lifecycle = Lifecycle::new(loaded.clone());
    let source = Source {
        result: Ok(SnvLoadReadResult {
            raw_data: Some(serde_json::json!({"patients": {}})),
            selections: vec![AnalysisSelection {
                patient_id,
                analysis_id: Some(Uuid::from_u128(11)),
            }],
        }),
    };

    let response =
        load_snvs_with(&source, &lifecycle, "session-b", "user-b", &[patient_id]).unwrap();

    assert_eq!(response.status, loaded.status);
    assert_eq!(response.load_id, loaded.load_id);
    assert_eq!(response.generation, loaded.generation);
    assert_ne!(response.duration_ms, loaded.duration_ms);
    assert!(lifecycle.publish_called.load(Ordering::SeqCst));
    assert!(!lifecycle.abort_called.load(Ordering::SeqCst));
    let command = lifecycle.published.lock().unwrap().clone().unwrap();
    assert_eq!(command.ticket.session_key, "session-b");
    assert_eq!(command.ticket.patient_ids, vec![patient_id]);
}

#[test]
fn technical_read_failure_aborts_the_ticket_and_keeps_the_old_cache() {
    let patient_id = Uuid::from_u128(1);
    let lifecycle = Lifecycle::new(empty_response(SnvLoadStatus::Loaded));
    let source = Source {
        result: Err("database unavailable".into()),
    };

    let error =
        load_snvs_with(&source, &lifecycle, "session-c", "user-c", &[patient_id]).unwrap_err();

    assert!(error.contains("database unavailable"));
    assert!(lifecycle.abort_called.load(Ordering::SeqCst));
    assert!(!lifecycle.publish_called.load(Ordering::SeqCst));
}

#[test]
fn session_cache_keys_are_stable_and_do_not_expose_the_session_token() {
    let token = "opaque-session-token";
    let first = session_cache_key(token);

    assert_eq!(first, session_cache_key(token));
    assert_ne!(first, session_cache_key("other-session-token"));
    assert!(!first.contains(token));
}

#[test]
fn openapi_spec_documents_the_snv_load_contract() {
    let specification = rocket_okapi::openapi_get_spec![UserApi::RestApi::ApiDef::loadSnvData];
    let document = serde_json::to_value(specification).unwrap();
    let operation = &document["paths"]["/loadSnvData"]["post"];

    assert_eq!(operation["requestBody"]["required"], true);
    assert!(
        operation["requestBody"]["content"]["application/json"]["schema"]["$ref"]
            .as_str()
            .is_some_and(|reference| reference.ends_with("/SnvLoadRequest"))
    );
    for status in ["200", "400", "401", "500"] {
        assert!(
            operation["responses"].get(status).is_some(),
            "OpenAPI response {status} is missing"
        );
    }
}

#[test]
fn cache_response_preserves_raw_data_and_variant_map() {
    let response = SnvCacheResponse {
        status: SnvLoadStatus::Loaded,
        load_id: Uuid::from_u128(100),
        generation: 2,
        patient_ids: vec![Uuid::from_u128(1)],
        created_at: "2026-08-03 12:00:00".to_owned(),
        raw_data: serde_json::json!({"patients": {"1": {"id": "1"}}}),
        variant_map: serde_json::json!({"by_variant": {"2": {"1": ["3"]}}}),
    };

    let document = serde_json::to_value(response).unwrap();
    assert_eq!(document["status"], "loaded");
    assert_eq!(document["generation"], 2);
    assert!(document["raw_data"]["patients"].is_object());
    assert!(document["variant_map"]["by_variant"].is_object());
}

#[test]
fn openapi_spec_documents_the_temporary_cache_endpoint() {
    let specification = rocket_okapi::openapi_get_spec![UserApi::RestApi::ApiDef::getSnvCache];
    let document = serde_json::to_value(specification).unwrap();
    let operation = &document["paths"]["/getSnvCache"]["get"];

    assert_eq!(operation["tags"][0], "Genetic data");
    assert!(operation["responses"].get("200").is_some());
    assert!(operation["responses"].get("404").is_some());
    assert!(operation["responses"].get("500").is_some());
}
