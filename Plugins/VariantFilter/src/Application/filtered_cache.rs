/// Short-lived, session-scoped cache for filtered SNV results.
///
/// The cache is bounded by an idle TTL, a maximum session count, and an estimated resident-memory
/// budget. It uses least-recently-used eviction and never evicts an actively computed result
/// because filter publication is atomic.
use crate::{
    Application::cache_policy::CachePolicy,
    Domain::raw_data::SnvRawData,
};
use chrono::{ NaiveDateTime, Utc };
use std::{
    collections::HashMap,
    sync::{ Mutex, MutexGuard, OnceLock },
    time::{ Duration, Instant },
};

const DEFAULT_IDLE_TTL: Duration = Duration::from_secs(10 * 60);
const DEFAULT_MAX_SESSIONS: usize = 16;
const DEFAULT_MAX_BYTES: usize = 128 * 1024 * 1024;
const RESIDENT_MEMORY_MULTIPLIER: usize = 2;
const ENTRY_OVERHEAD_BYTES: usize = 2 * 1024;

static FILTERED_RESULT_CACHE: OnceLock<InMemoryFilteredResultCache> = OnceLock::new();

pub fn shared_filtered_result_cache() -> &'static InMemoryFilteredResultCache {
    FILTERED_RESULT_CACHE.get_or_init(|| {
        InMemoryFilteredResultCache::with_policy(CachePolicy::from_env(
            "VARIANT_FILTER_FILTERED_CACHE",
            CachePolicy::new(DEFAULT_IDLE_TTL, DEFAULT_MAX_SESSIONS, DEFAULT_MAX_BYTES),
        ))
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilteredResultEntry {
    pub session_key: String,
    pub user_id: String,
    pub raw_load_generation: u64,
    pub settings_fingerprint: String,
    pub raw_data: SnvRawData,
    pub kept_variant_count: usize,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilteredCacheError {
    Poisoned,
    OwnerMismatch,
    CapacityExceeded,
    EntryTooLarge,
    SizingFailed,
}

impl std::fmt::Display for FilteredCacheError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Poisoned => "filtered result cache lock is poisoned",
            Self::OwnerMismatch => "filtered result cache session owner does not match authenticated user",
            Self::CapacityExceeded => "filtered result cache capacity is exhausted",
            Self::EntryTooLarge => "filtered result cache entry exceeds the configured memory budget",
            Self::SizingFailed => "filtered result cache entry size could not be estimated",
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

#[derive(Debug)]
struct CachedEntry {
    entry: FilteredResultEntry,
    resident_bytes: usize,
    last_accessed: Instant,
}

#[derive(Debug)]
pub struct InMemoryFilteredResultCache {
    sessions: Mutex<HashMap<String, CachedEntry>>,
    policy: CachePolicy,
}

impl Default for InMemoryFilteredResultCache {
    fn default() -> Self {
        Self::with_policy(CachePolicy::from_env(
            "VARIANT_FILTER_FILTERED_CACHE",
            CachePolicy::new(DEFAULT_IDLE_TTL, DEFAULT_MAX_SESSIONS, DEFAULT_MAX_BYTES),
        ))
    }
}

impl InMemoryFilteredResultCache {
    pub fn with_policy(policy: CachePolicy) -> Self {
        Self { sessions: Mutex::new(HashMap::new()), policy }
    }

    fn lock(&self) -> Result<MutexGuard<'_, HashMap<String, CachedEntry>>, FilteredCacheError> {
        self.sessions.lock().map_err(|_| FilteredCacheError::Poisoned)
    }

    fn prune_expired(&self, sessions: &mut HashMap<String, CachedEntry>, now: Instant) {
        let ttl = self.policy.idle_ttl;
        sessions.retain(|_, state| now.duration_since(state.last_accessed) <= ttl);
    }

    fn estimate_entry_bytes(&self, entry: &FilteredResultEntry) -> Result<usize, FilteredCacheError> {
        let serialized = serde_json::to_vec(&entry.raw_data)
            .map_err(|_| FilteredCacheError::SizingFailed)?
            .len();
        Ok(
            serialized
                .saturating_mul(RESIDENT_MEMORY_MULTIPLIER)
                .saturating_add(entry.session_key.len())
                .saturating_add(entry.user_id.len())
                .saturating_add(entry.settings_fingerprint.len())
                .saturating_add(ENTRY_OVERHEAD_BYTES)
        )
    }

    fn evict_until_room(
        &self,
        sessions: &mut HashMap<String, CachedEntry>,
        required_bytes: usize,
        protected_session: Option<&str>,
    ) -> bool {
        loop {
            let total_bytes: usize = sessions.values().map(|state| state.resident_bytes).sum();
            if sessions.len() < self.policy.max_sessions
                && total_bytes.saturating_add(required_bytes) <= self.policy.max_bytes
            {
                return true;
            }

            let candidate = sessions
                .iter()
                .filter(|(key, _)| protected_session.is_none_or(|protected| key.as_str() != protected))
                .min_by_key(|(_, state)| state.last_accessed)
                .map(|(key, _)| key.clone());
            let Some(candidate) = candidate else {
                return false;
            };
            sessions.remove(&candidate);
        }
    }
}

impl FilteredResultCacheStore for InMemoryFilteredResultCache {
    fn publish(&self, entry: FilteredResultEntry) -> Result<(), FilteredCacheError> {
        let resident_bytes = self.estimate_entry_bytes(&entry)?;
        if resident_bytes > self.policy.max_bytes {
            return Err(FilteredCacheError::EntryTooLarge);
        }

        let mut sessions = self.lock()?;
        self.prune_expired(&mut sessions, Instant::now());
        if let Some(existing) = sessions.remove(&entry.session_key) {
            let _ = existing;
        }
        if !self.evict_until_room(&mut sessions, resident_bytes, Some(&entry.session_key)) {
            return Err(FilteredCacheError::CapacityExceeded);
        }
        sessions.insert(
            entry.session_key.clone(),
            CachedEntry { entry, resident_bytes, last_accessed: Instant::now() },
        );
        Ok(())
    }

    fn current(
        &self,
        session_key: &str,
        user_id: &str
    ) -> Result<Option<FilteredResultEntry>, FilteredCacheError> {
        let mut sessions = self.lock()?;
        self.prune_expired(&mut sessions, Instant::now());
        match sessions.get_mut(session_key) {
            None => Ok(None),
            Some(state) if state.entry.user_id == user_id => {
                state.last_accessed = Instant::now();
                Ok(Some(state.entry.clone()))
            }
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
    fn ttl_expires_idle_results() {
        let cache = InMemoryFilteredResultCache::with_policy(CachePolicy::new(Duration::from_millis(5), 16, 1024 * 1024));
        cache.publish(entry("session-1", "user-1")).unwrap();
        std::thread::sleep(Duration::from_millis(15));
        assert_eq!(cache.current("session-1", "user-1").unwrap(), None);
    }

    #[test]
    fn current_refreshes_idle_ttl() {
        let cache = InMemoryFilteredResultCache::with_policy(CachePolicy::new(Duration::from_millis(20), 16, 1024 * 1024));
        cache.publish(entry("session-1", "user-1")).unwrap();
        std::thread::sleep(Duration::from_millis(10));
        assert!(cache.current("session-1", "user-1").unwrap().is_some());
        std::thread::sleep(Duration::from_millis(15));
        assert!(cache.current("session-1", "user-1").unwrap().is_some());
    }

    #[test]
    fn entry_larger_than_memory_budget_is_rejected() {
        let cache = InMemoryFilteredResultCache::with_policy(CachePolicy::new(Duration::from_secs(60), 16, 1));
        assert_eq!(cache.publish(entry("session-a", "user")), Err(FilteredCacheError::EntryTooLarge));
    }

    #[test]
    fn max_sessions_evicts_the_least_recently_used_result() {
        let cache = InMemoryFilteredResultCache::with_policy(CachePolicy::new(Duration::from_secs(60), 2, 1024 * 1024));
        cache.publish(entry("session-a", "user")).unwrap();
        cache.publish(entry("session-b", "user")).unwrap();
        assert!(cache.current("session-a", "user").unwrap().is_some());
        cache.publish(entry("session-c", "user")).unwrap();
        assert!(cache.current("session-a", "user").unwrap().is_some());
        assert!(cache.current("session-b", "user").unwrap().is_none());
        assert!(cache.current("session-c", "user").unwrap().is_some());
    }
}
