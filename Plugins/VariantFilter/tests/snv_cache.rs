use VariantFilter::{
    Application::cache::{InMemorySnvCache, SnvCacheError, SnvCacheStore},
    Domain::{SnvDataset, SnvRawData},
};
use uuid::Uuid;

fn empty_dataset() -> SnvDataset {
    SnvDataset::try_from_raw_data(SnvRawData::default()).unwrap()
}

#[test]
fn successful_publications_increment_generation_without_counting_aborted_attempts() {
    let cache = InMemorySnvCache::default();
    let session = "session-a";

    let abandoned = cache.begin_load(session, "user-a", vec![]).unwrap();
    cache.abort_load(&abandoned).unwrap();
    assert!(cache.current(session).unwrap().is_none());

    let first = cache.begin_load(session, "user-a", vec![Uuid::from_u128(1)]).unwrap();
    let first_entry = cache
        .publish(first, vec![Uuid::from_u128(1)], empty_dataset())
        .unwrap();
    assert_eq!(first_entry.generation, 1);

    let second = cache.begin_load(session, "user-a", vec![Uuid::from_u128(2)]).unwrap();
    let second_entry = cache
        .publish(second, vec![Uuid::from_u128(2)], empty_dataset())
        .unwrap();
    assert_eq!(second_entry.generation, 2);
    assert_eq!(
        cache.current(session).unwrap().unwrap().patient_ids,
        vec![Uuid::from_u128(2)]
    );
}

#[test]
fn older_parallel_load_cannot_replace_a_newer_publication() {
    let cache = InMemorySnvCache::default();
    let session = "session-a";
    let older = cache.begin_load(session, "user-a", vec![Uuid::from_u128(1)]).unwrap();
    let newer = cache.begin_load(session, "user-a", vec![Uuid::from_u128(2)]).unwrap();

    let published = cache
        .publish(newer, vec![Uuid::from_u128(2)], empty_dataset())
        .unwrap();
    assert_eq!(published.generation, 1);

    let error = cache
        .publish(older, vec![Uuid::from_u128(1)], empty_dataset())
        .unwrap_err();
    assert_eq!(error, SnvCacheError::StaleLoad);
    assert_eq!(
        cache.current(session).unwrap().unwrap().patient_ids,
        vec![Uuid::from_u128(2)]
    );
}

#[test]
fn cache_is_session_isolated_and_can_be_cleared_on_session_discard() {
    let cache = InMemorySnvCache::default();
    let session_a = "session-a";
    let session_b = "session-b";

    let load_a = cache
        .begin_load(session_a, "same-user", vec![Uuid::from_u128(1)])
        .unwrap();
    let load_b = cache
        .begin_load(session_b, "same-user", vec![Uuid::from_u128(2)])
        .unwrap();
    cache
        .publish(load_a, vec![Uuid::from_u128(1)], empty_dataset())
        .unwrap();
    cache
        .publish(load_b, vec![Uuid::from_u128(2)], empty_dataset())
        .unwrap();

    cache.clear(session_a).unwrap();
    assert!(cache.current(session_a).unwrap().is_none());
    assert_eq!(
        cache.current(session_b).unwrap().unwrap().patient_ids,
        vec![Uuid::from_u128(2)]
    );
}
