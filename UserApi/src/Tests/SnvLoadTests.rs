use Entities::Data::SnvLoad::{
    ClearSnvCacheRequest,
    GetSnvCacheRequest,
    LoadSnvDataRequest,
    SnvCacheCommand,
    SnvCacheResponse,
    SnvLoadStatus,
};
use UserApi::{
    ApiHelper::ApiCallsForVariantFilter::session_cache_key,
    RestApi::SnvLoad::SnvLoadRequest,
};
use uuid::Uuid;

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
        (SnvLoadRequest {
            patient_ids: vec![],
        })
            .validate()
            .is_err()
    );
    assert!(
        (SnvLoadRequest {
            patient_ids: vec![Uuid::from_u128(1), Uuid::from_u128(1)],
        })
            .validate()
            .is_err()
    );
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
fn load_and_cache_transport_contracts_are_typed() {
    let patient_id = Uuid::from_u128(1);
    let load = LoadSnvDataRequest {
        session_key: "session-a".to_owned(),
        user_id: "user-a".to_owned(),
        patient_ids: vec![patient_id],
    };
    let encoded = serde_json::to_value(load).unwrap();
    assert_eq!(encoded["session_key"], "session-a");
    assert_eq!(encoded["user_id"], "user-a");
    assert_eq!(encoded["patient_ids"][0], serde_json::json!(patient_id));

    let get = SnvCacheCommand::Get(GetSnvCacheRequest {
        session_key: "session-a".to_owned(),
        user_id: "user-a".to_owned(),
    });
    let encoded = serde_json::to_value(get).unwrap();
    assert_eq!(encoded["operation"], "get");
    assert_eq!(encoded["payload"]["session_key"], "session-a");

    let clear = SnvCacheCommand::Clear(ClearSnvCacheRequest {
        session_key: "session-a".to_owned(),
    });
    let encoded = serde_json::to_value(clear).unwrap();
    assert_eq!(encoded["operation"], "clear");
    assert_eq!(encoded["payload"]["session_key"], "session-a");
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
