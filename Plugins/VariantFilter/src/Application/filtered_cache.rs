/// `FilteredResultCache`: the third, short-lived session-scoped cache tier (`EZF-EFI-T-008`).
///
/// Mirrors the ownership/session-isolation shape of `Application/cache.rs`'s
/// `InMemorySnvCache`, but is simpler: a filter evaluation is one in-process computation over
/// already-cached data (no external I/O to stream), so there is no begin/publish ticket for an
/// in-flight attempt — starting a new evaluation and publishing its result is one atomic
/// replace under the lock. Per the contract: starting a new filter evaluation removes the prior
/// result; a successful evaluation publishes its replacement atomically; a failed request
/// leaves no filtered result for that newly started evaluation (nothing is written on `Err`).
/// This cache never mutates `RawDataCache`/`TransformedVariantCache`.
use crate::Domain::raw_data::SnvRawData;
use chrono::{ NaiveDateTime, Utc };
use std::{ collections::HashMap, sync::{ Mutex, MutexGuard, OnceLock } };

static FILTERED_RESULT_CACHE: OnceLock<InMemoryFilteredResultCache> = OnceLock::new();

pub fn shared_filtered_result_cache() -> &'static InMemoryFilteredResultCache {
    FILTERED_RESULT_CACHE.get_or_init(InMemoryFilteredResultCache::default)
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilteredResultEntry {
    pub session_key: String,
    pub user_id: String,
    /// The `RawDataCache` generation this result was computed from, so a later consumer (e.g.
    /// pagination, `EZF-EFI-T-009`) can detect that the raw cache moved on since this snapshot.
    pub raw_load_generation: u64,
    /// A deterministic serialization of the `FilterSettings` this result was computed for.
    pub settings_fingerprint: String,
    pub raw_data: SnvRawData,
    pub kept_variant_count: usize,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilteredCacheError {
    Poisoned,
    OwnerMismatch,
}

impl std::fmt::Display for FilteredCacheError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Poisoned => "filtered result cache lock is poisoned",
            Self::OwnerMismatch => "filtered result cache session owner does not match authenticated user",
        })
    }
}

impl std::error::Error for FilteredCacheError {}

pub trait FilteredResultCacheStore: Send + Sync {
    fn publish(&self, entry: FilteredResultEntry) -> Result<(), FilteredCacheError>;
    fn current(
        &self,
        session_key: &str,
        user_id: &str
    ) -> Result<Option<FilteredResultEntry>, FilteredCacheError>;
    fn clear(&self, session_key: &str) -> Result<(), FilteredCacheError>;
}

#[derive(Debug, Default)]
pub struct InMemoryFilteredResultCache {
    sessions: Mutex<HashMap<String, FilteredResultEntry>>,
}

impl InMemoryFilteredResultCache {
    fn lock(&self) -> Result<MutexGuard<'_, HashMap<String, FilteredResultEntry>>, FilteredCacheError> {
        self.sessions.lock().map_err(|_| FilteredCacheError::Poisoned)
    }
}

impl FilteredResultCacheStore for InMemoryFilteredResultCache {
    fn publish(&self, entry: FilteredResultEntry) -> Result<(), FilteredCacheError> {
        let mut sessions = self.lock()?;
        sessions.insert(entry.session_key.clone(), entry);
        Ok(())
    }

    fn current(
        &self,
        session_key: &str,
        user_id: &str
    ) -> Result<Option<FilteredResultEntry>, FilteredCacheError> {
        let sessions = self.lock()?;
        match sessions.get(session_key) {
            None => Ok(None),
            Some(entry) if entry.user_id == user_id => Ok(Some(entry.clone())),
            Some(_) => Err(FilteredCacheError::OwnerMismatch),
        }
    }

    fn clear(&self, session_key: &str) -> Result<(), FilteredCacheError> {
        self.lock()?.remove(session_key);
        Ok(())
    }
}

/// A deterministic fingerprint for a `FilterSettings` payload. `FilterSettings` has no
/// `HashMap`/set fields, so `serde_json::to_string` already serializes fields in declaration
/// order and vectors in submitted order — stable enough to compare "same settings" without a
/// cryptographic hash (this is a cache key, not a security boundary).
pub fn settings_fingerprint<T: serde::Serialize>(settings: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string(settings)
}

pub fn now() -> NaiveDateTime {
    Utc::now().naive_utc()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(session_key: &str, user_id: &str) -> FilteredResultEntry {
        FilteredResultEntry {
            session_key: session_key.to_owned(),
            user_id: user_id.to_owned(),
            raw_load_generation: 1,
            settings_fingerprint: "fingerprint".to_owned(),
            raw_data: SnvRawData::default(),
            kept_variant_count: 0,
            created_at: now(),
        }
    }

    #[test]
    fn publish_then_current_round_trips_for_the_owning_user() {
        let cache = InMemoryFilteredResultCache::default();
        cache.publish(entry("session-1", "user-1")).unwrap();
        let current = cache.current("session-1", "user-1").unwrap();
        assert_eq!(current.map(|entry| entry.session_key), Some("session-1".to_owned()));
    }

    #[test]
    fn current_rejects_a_different_user() {
        let cache = InMemoryFilteredResultCache::default();
        cache.publish(entry("session-1", "user-1")).unwrap();
        assert_eq!(cache.current("session-1", "user-2"), Err(FilteredCacheError::OwnerMismatch));
    }

    #[test]
    fn a_new_evaluation_replaces_the_previous_result_atomically() {
        let cache = InMemoryFilteredResultCache::default();
        cache.publish(entry("session-1", "user-1")).unwrap();
        let mut second = entry("session-1", "user-1");
        second.kept_variant_count = 5;
        cache.publish(second).unwrap();
        let current = cache.current("session-1", "user-1").unwrap().unwrap();
        assert_eq!(current.kept_variant_count, 5);
    }

    #[test]
    fn clear_removes_the_session_entry() {
        let cache = InMemoryFilteredResultCache::default();
        cache.publish(entry("session-1", "user-1")).unwrap();
        cache.clear("session-1").unwrap();
        assert_eq!(cache.current("session-1", "user-1").unwrap(), None);
    }
}
