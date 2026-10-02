use std::sync::atomic::{ AtomicUsize, Ordering };
use PluginContracts::ApiContract::{ PluginCancellation, PluginSessionContext };
use uuid::Uuid;
use VariantFilter::{
    Application::{
        cache::{ SnvCacheStore, current_cache_response, shared_snv_cache },
        load::{ SnvLoadSource, load_snvs_with },
    },
    Domain::{ SnvDataset, SnvRawData },
    Entities::SnvLoad::{ LoadSnvDataRequest, SnvLoadStatus },
};

struct Source {
    calls: AtomicUsize,
    result: Result<String, String>,
}

impl Source {
    fn returning(result: Result<String, String>) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            result,
        }
    }
}

impl SnvLoadSource for Source {
    fn load(&self, _user_id: &str, _patient_ids: &[Uuid]) -> Result<String, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.result.clone()
    }
}

fn publish_empty_dataset(
    cache: &dyn SnvCacheStore,
    session_key: &str,
    user_id: &str,
    patient_id: Uuid
) -> Uuid {
    let ticket = cache.begin_load(session_key, user_id, vec![patient_id]).unwrap();
    let load_id = ticket.load_id;
    cache
        .publish(
            ticket,
            vec![patient_id],
            SnvDataset::try_from_raw_data(SnvRawData::default()).unwrap()
        )
        .unwrap();
    load_id
}

#[test]
fn manifest_uses_endpoint_local_services_without_protocol_functions() {
    let plugin = VariantFilter::CreatePlugin();
    let manifest = plugin.manifest();

    assert!(manifest.functions.is_empty());
    assert!(manifest.endpoints.iter().any(|endpoint| endpoint.path == "/loadSnvData"));
    assert!(manifest.endpoints.iter().any(|endpoint| endpoint.path == "/getSnvCache"));
}

#[test]
fn plugin_lifecycle_has_no_protocol_operation() {
    let mut plugin = VariantFilter::CreatePlugin();
    assert_eq!(plugin.name(), "VariantFilter");
    assert!(!plugin.isLoaded());
    assert!(plugin.on_load());
    assert!(plugin.to_box().isLoaded());

    assert!(plugin.on_unload(&PluginCancellation::uncancelled()));
    assert!(!plugin.isLoaded());
}

#[test]
fn source_failure_aborts_the_attempt_and_does_not_publish() {
    let source = Source::returning(Err("database unavailable".to_owned()));
    let request = LoadSnvDataRequest {
        session_key: "session-error".to_owned(),
        user_id: "user-error".to_owned(),
        patient_ids: vec![Uuid::from_u128(3)],
    };

    let cache = shared_snv_cache();
    cache.clear(&request.session_key).unwrap();
    let error = load_snvs_with(&source, cache, &request, "user-error").unwrap_err();

    assert!(error.to_string().contains("database unavailable"));
    assert!(cache.current(&request.session_key).unwrap().is_none());
}

#[test]
fn missing_analysis_returns_not_loaded_without_publishing() {
    let patient_id = Uuid::from_u128(4);
    let source = Source::returning(
        Ok(
            serde_json::json!({
            "selections": [{
                "patient_id": patient_id,
                "analysis_id": null
            }]
        }).to_string()
        )
    );
    let request = LoadSnvDataRequest {
        session_key: "session-no-analysis".to_owned(),
        user_id: "user-no-analysis".to_owned(),
        patient_ids: vec![patient_id],
    };
    let cache = shared_snv_cache();
    cache.clear(&request.session_key).unwrap();

    let response = load_snvs_with(&source, cache, &request, &request.user_id).unwrap();

    assert_eq!(response.status, SnvLoadStatus::NotLoaded);
    assert_eq!(response.warnings.len(), 1);
    assert!(cache.current(&request.session_key).unwrap().is_none());
}

#[test]
fn get_cache_enforces_the_owner_and_session_close_clears_only_its_cache() {
    let session_key = "process-tracker-cache-command".to_owned();
    let other_session_key = "process-tracker-other-cache".to_owned();
    let patient_id = Uuid::from_u128(5);
    let cache = shared_snv_cache();
    publish_empty_dataset(cache, &session_key, "user-cache", patient_id);
    publish_empty_dataset(cache, &other_session_key, "user-cache", patient_id);

    let current = current_cache_response(cache, &session_key, "user-cache").unwrap().unwrap();
    assert_eq!(current.patient_ids, vec![patient_id]);
    assert!(current_cache_response(cache, &session_key, "other-user").is_err());

    let plugin = VariantFilter::CreatePlugin();

    plugin
        .on_session_closed(
            &PluginSessionContext::new(session_key.clone()),
            &PluginCancellation::uncancelled()
        )
        .unwrap();

    assert!(cache.current(&session_key).unwrap().is_none());
    assert!(cache.current(&other_session_key).unwrap().is_some());
    cache.clear(&other_session_key).unwrap();
}

#[test]
fn session_close_rejects_an_empty_opaque_identifier() {
    let plugin = VariantFilter::CreatePlugin();

    let error = plugin
        .on_session_closed(&PluginSessionContext::new("   "), &PluginCancellation::uncancelled())
        .unwrap_err();

    assert_eq!(error.code, "variant_filter_session_id_missing");
}
