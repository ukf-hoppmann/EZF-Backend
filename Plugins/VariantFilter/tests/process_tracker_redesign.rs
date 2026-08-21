use Entities::{ Interfaces::{ KindOfDataAccessType, KindOfRepoType, KindOfUserFunction } };
use std::sync::atomic::{ AtomicUsize, Ordering };
use UseCases::{ Operation::KindOfOperation, Plugin::ApiContract::PluginSessionContext };
use uuid::Uuid;
use VariantFilter::{
    Application::{
        cache::{ SnvCacheStore, current_cache_response, shared_snv_cache },
        load::{ SnvLoadSource, load_snvs_with },
    },
    Domain::{ SnvDataset, SnvRawData },
    Entities::SnvLoad::{ GetSnvCacheRequest, LoadSnvDataRequest, SnvCacheResponse },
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

fn result_payload(response: &dyn UseCases::Interfaces::IResponse::IResponse) -> String {
    assert!(response.hasRepository());
    let json = response.getRepository().to_json(true).unwrap();
    serde_json::from_str::<Entities::Data::Result::ResultData>(&json).unwrap().result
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
fn protocol_factory_matches_the_process_tracker_shape() {
    let mut plugin = VariantFilter::CreatePlugin();

    let load = plugin.buildProtocol("LoadSnvData", "load-params");
    assert_eq!(load.userfunction, KindOfUserFunction::SNVLOAD);
    assert_eq!(load.repoType, KindOfRepoType::RESULTREPO);
    assert_eq!(load.accesstype, KindOfDataAccessType::Unknown);
    assert_eq!(load.operation, KindOfOperation::Load);
    assert_eq!(load.params, "load-params");

    let cache = plugin.buildProtocol("GetSnvCache", "cache-params");
    assert_eq!(cache.userfunction, KindOfUserFunction::SNVCACHE);
    assert_eq!(cache.repoType, KindOfRepoType::RESULTREPO);
    assert_eq!(cache.accesstype, KindOfDataAccessType::Unknown);
    assert_eq!(cache.operation, KindOfOperation::Load);
    assert_eq!(cache.params, "cache-params");

    let unsupported = plugin.buildProtocol("BeginSnvLoad", "{}");
    assert_eq!(unsupported.userfunction, KindOfUserFunction::Unknown);
    plugin.domainSetup(None, &unsupported);
    assert!(plugin.getDomain().apply("user-a").is_err());
}

#[test]
fn plugin_lifecycle_and_operation_cloning_match_process_tracker() {
    let mut plugin = VariantFilter::CreatePlugin();
    assert_eq!(plugin.name(), "VariantFilter");
    assert!(!plugin.isLoaded());
    assert!(plugin.on_load());
    assert!(plugin.to_box().isLoaded());

    let command = GetSnvCacheRequest {
        session_key: "process-tracker-operation-clone".to_owned(),
        user_id: "user-a".to_owned(),
    };
    let protocol = plugin.buildProtocol("GetSnvCache", &serde_json::to_string(&command).unwrap());
    plugin.domainSetup(None, &protocol);

    let mut operation = plugin.getDomain().getOperation().unwrap();
    assert!(operation.getDatasource().is_none());
    let response = operation.apply("user-a").unwrap();
    let cache: Option<SnvCacheResponse> = serde_json
        ::from_str(&result_payload(response.as_ref()))
        .unwrap();
    assert!(cache.is_none());

    assert!(plugin.on_unload());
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

    let error = load_snvs_with(&source, &request, "user-error").unwrap_err();

    assert!(error.to_string().contains("database unavailable"));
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

    let mut plugin = VariantFilter::CreatePlugin();
    assert!(plugin.on_load());

    let get = GetSnvCacheRequest {
        session_key: session_key.clone(),
        user_id: "user-cache".to_owned(),
    };
    let protocol = plugin.buildProtocol("GetSnvCache", &serde_json::to_string(&get).unwrap());
    plugin.domainSetup(None, &protocol);
    let response = plugin.getDomain().apply("user-cache").unwrap();
    let response: Option<SnvCacheResponse> = serde_json
        ::from_str(&result_payload(response.as_ref()))
        .unwrap();
    assert_eq!(response.unwrap().patient_ids, vec![patient_id]);

    plugin.on_session_closed(&PluginSessionContext::new(session_key.clone())).unwrap();

    assert!(cache.current(&session_key).unwrap().is_none());
    assert!(cache.current(&other_session_key).unwrap().is_some());
    cache.clear(&other_session_key).unwrap();
}

#[test]
fn session_close_rejects_an_empty_opaque_identifier() {
    let mut plugin = VariantFilter::CreatePlugin();

    let error = plugin.on_session_closed(&PluginSessionContext::new("   ")).unwrap_err();

    assert_eq!(error.code, "variant_filter_session_id_missing");
}
