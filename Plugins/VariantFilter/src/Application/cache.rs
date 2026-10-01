/// In-memory cache implementation for SNV (Single Nucleotide Variant) dataset loading operations.
///
/// The cache is session based and bounded by an idle TTL, a maximum session count, and an
/// estimated resident-memory budget. Eviction is least-recently-used among inactive sessions;
/// an in-flight load is never evicted.
use crate::{
    Application::cache_policy::CachePolicy,
    Domain::SnvDataset,
    Entities::SnvLoad::{ SnvCacheResponse, SnvLoadStatus, SnvLoadTicket },
};
use chrono::{ NaiveDateTime, Utc };
use std::{
    collections::HashMap,
    sync::{ Mutex, MutexGuard, OnceLock },
    time::{ Duration, Instant },
};
use uuid::Uuid;

const DEFAULT_IDLE_TTL: Duration = Duration::from_secs(30 * 60);
const DEFAULT_MAX_SESSIONS: usize = 16;
const DEFAULT_MAX_BYTES: usize = 256 * 1024 * 1024;
const RESIDENT_MEMORY_MULTIPLIER: usize = 2;
const ENTRY_OVERHEAD_BYTES: usize = 4 * 1024;

static SNV_CACHE: OnceLock<InMemorySnvCache> = OnceLock::new();

pub fn shared_snv_cache() -> &'static InMemorySnvCache {
    SNV_CACHE.get_or_init(|| {
        InMemorySnvCache::with_policy(
            CachePolicy::from_env(
                "VARIANT_FILTER_SNV_CACHE",
                CachePolicy::new(DEFAULT_IDLE_TTL, DEFAULT_MAX_SESSIONS, DEFAULT_MAX_BYTES)
            )
        )
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnvCacheEntry {
    pub session_key: String,
    pub user_id: String,
    pub load_id: Uuid,
    pub generation: u64,
    pub patient_ids: Vec<Uuid>,
    pub dataset: SnvDataset,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnvCacheError {
    Poisoned,
    UnknownLoad,
    StaleLoad,
    OwnerMismatch,
    CapacityExceeded,
    EntryTooLarge,
    SizingFailed,
}

impl std::fmt::Display for SnvCacheError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Poisoned => "SNV cache lock is poisoned",
            Self::UnknownLoad => "SNV load ticket is unknown",
            Self::StaleLoad => "SNV load ticket is stale",
            Self::OwnerMismatch => "SNV load ticket does not match its session owner",
            Self::CapacityExceeded =>
                "SNV cache capacity is exhausted by active sessions or entries",
            Self::EntryTooLarge => "SNV cache entry exceeds the configured memory budget",
            Self::SizingFailed => "SNV cache entry size could not be estimated",
        })
    }
}

impl std::error::Error for SnvCacheError {}

#[derive(Debug)]
pub enum SnvCacheAccessError {
    Cache(SnvCacheError),
    OwnerMismatch,
    Serialization(serde_json::Error),
}

impl std::fmt::Display for SnvCacheAccessError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cache(error) => write!(formatter, "SNV cache access failed: {error}"),
            Self::OwnerMismatch =>
                formatter.write_str("SNV cache session owner does not match authenticated user"),
            Self::Serialization(error) => {
                write!(formatter, "SNV cache serialization failed: {error}")
            }
        }
    }
}

impl std::error::Error for SnvCacheAccessError {}

pub trait SnvCacheStore: Send + Sync {
    fn begin_load(
        &self,
        session_key: &str,
        user_id: &str,
        patient_ids: Vec<Uuid>
    ) -> Result<SnvLoadTicket, SnvCacheError>;

    fn publish(
        &self,
        ticket: SnvLoadTicket,
        patient_ids: Vec<Uuid>,
        dataset: SnvDataset
    ) -> Result<SnvCacheEntry, SnvCacheError>;

    fn abort_load(&self, ticket: &SnvLoadTicket) -> Result<(), SnvCacheError>;

    fn current(&self, session_key: &str) -> Result<Option<SnvCacheEntry>, SnvCacheError>;

    fn clear(&self, session_key: &str) -> Result<(), SnvCacheError>;
}

#[derive(Debug)]
struct SessionState {
    latest_attempt: u64,
    generation: u64,
    active_ticket: Option<SnvLoadTicket>,
    current: Option<SnvCacheEntry>,
    resident_bytes: usize,
    last_accessed: Instant,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            latest_attempt: 0,
            generation: 0,
            active_ticket: None,
            current: None,
            resident_bytes: 0,
            last_accessed: Instant::now(),
        }
    }
}

#[derive(Debug)]
pub struct InMemorySnvCache {
    sessions: Mutex<HashMap<String, SessionState>>,
    policy: CachePolicy,
}

impl Default for InMemorySnvCache {
    fn default() -> Self {
        Self::with_policy(
            CachePolicy::from_env(
                "VARIANT_FILTER_SNV_CACHE",
                CachePolicy::new(DEFAULT_IDLE_TTL, DEFAULT_MAX_SESSIONS, DEFAULT_MAX_BYTES)
            )
        )
    }
}

impl InMemorySnvCache {
    pub fn with_policy(policy: CachePolicy) -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            policy,
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, HashMap<String, SessionState>>, SnvCacheError> {
        self.sessions.lock().map_err(|_| SnvCacheError::Poisoned)
    }

    fn prune_expired(&self, sessions: &mut HashMap<String, SessionState>, now: Instant) {
        let ttl = self.policy.idle_ttl;
        sessions.retain(|_, state| {
            state.active_ticket.is_some() || now.duration_since(state.last_accessed) <= ttl
        });
    }

    fn evict_until_room(
        &self,
        sessions: &mut HashMap<String, SessionState>,
        required_bytes: usize,
        protected_session: Option<&str>
    ) -> bool {
        loop {
            let total_bytes: usize = sessions
                .values()
                .map(|state| state.resident_bytes)
                .sum();
            let session_room = sessions.len() < self.policy.max_sessions;
            let memory_room = total_bytes.saturating_add(required_bytes) <= self.policy.max_bytes;
            if session_room && memory_room {
                return true;
            }

            let candidate = sessions
                .iter()
                .filter(|(key, state)| {
                    state.active_ticket.is_none() &&
                        protected_session.is_none_or(|protected| key.as_str() != protected)
                })
                .min_by_key(|(_, state)| state.last_accessed)
                .map(|(key, _)| key.clone());

            let Some(candidate) = candidate else {
                return false;
            };
            sessions.remove(&candidate);
        }
    }

    fn estimate_entry_bytes(&self, entry: &SnvCacheEntry) -> Result<usize, SnvCacheError> {
        let footprint = entry.dataset
            .serialized_footprint()
            .map_err(|_| SnvCacheError::SizingFailed)?;
        let dynamic = entry.session_key
            .len()
            .saturating_add(entry.user_id.len())
            .saturating_add(entry.patient_ids.len().saturating_mul(std::mem::size_of::<Uuid>()));
        Ok(
            footprint.combined_bytes
                .saturating_mul(RESIDENT_MEMORY_MULTIPLIER)
                .saturating_add(dynamic)
                .saturating_add(ENTRY_OVERHEAD_BYTES)
        )
    }
}

impl SnvCacheStore for InMemorySnvCache {
    fn begin_load(
        &self,
        session_key: &str,
        user_id: &str,
        patient_ids: Vec<Uuid>
    ) -> Result<SnvLoadTicket, SnvCacheError> {
        let mut sessions = self.lock()?;
        self.prune_expired(&mut sessions, Instant::now());

        if let Some(state) = sessions.get_mut(session_key) {
            state.last_accessed = Instant::now();
            state.latest_attempt = state.latest_attempt.saturating_add(1);
            let ticket = SnvLoadTicket {
                session_key: session_key.to_owned(),
                user_id: user_id.to_owned(),
                patient_ids,
                load_id: Uuid::new_v4(),
                attempt: state.latest_attempt,
            };
            state.active_ticket = Some(ticket.clone());
            return Ok(ticket);
        }

        if sessions.len() >= self.policy.max_sessions {
            if !self.evict_until_room(&mut sessions, 0, Some(session_key)) {
                return Err(SnvCacheError::CapacityExceeded);
            }
        }

        let mut state = SessionState::default();
        state.latest_attempt = 1;
        state.last_accessed = Instant::now();
        let ticket = SnvLoadTicket {
            session_key: session_key.to_owned(),
            user_id: user_id.to_owned(),
            patient_ids,
            load_id: Uuid::new_v4(),
            attempt: state.latest_attempt,
        };
        state.active_ticket = Some(ticket.clone());
        sessions.insert(session_key.to_owned(), state);
        Ok(ticket)
    }

    fn publish(
        &self,
        ticket: SnvLoadTicket,
        patient_ids: Vec<Uuid>,
        dataset: SnvDataset
    ) -> Result<SnvCacheEntry, SnvCacheError> {
        let entry = {
            let mut sessions = self.lock()?;
            self.prune_expired(&mut sessions, Instant::now());
            let (generation, old_bytes) = {
                let state = sessions.get(&ticket.session_key).ok_or(SnvCacheError::UnknownLoad)?;
                let Some(active) = state.active_ticket.as_ref() else {
                    return if ticket.attempt < state.latest_attempt {
                        Err(SnvCacheError::StaleLoad)
                    } else {
                        Err(SnvCacheError::UnknownLoad)
                    };
                };
                if active.user_id != ticket.user_id || active.session_key != ticket.session_key {
                    return Err(SnvCacheError::OwnerMismatch);
                }
                if active.attempt != ticket.attempt || active.load_id != ticket.load_id {
                    return Err(SnvCacheError::StaleLoad);
                }
                (state.generation.saturating_add(1), state.resident_bytes)
            };

            let entry = SnvCacheEntry {
                session_key: ticket.session_key.clone(),
                user_id: ticket.user_id,
                load_id: ticket.load_id,
                generation,
                patient_ids,
                dataset,
                created_at: Utc::now().naive_utc(),
            };
            let entry_bytes = self.estimate_entry_bytes(&entry)?;
            if entry_bytes > self.policy.max_bytes {
                return Err(SnvCacheError::EntryTooLarge);
            }

            let total_without_current = sessions
                .values()
                .map(|candidate| candidate.resident_bytes)
                .sum::<usize>()
                .saturating_sub(old_bytes);
            let mut current_total = total_without_current;
            while current_total.saturating_add(entry_bytes) > self.policy.max_bytes {
                let candidate = sessions
                    .iter()
                    .filter(|(key, candidate)| {
                        key.as_str() != ticket.session_key && candidate.active_ticket.is_none()
                    })
                    .min_by_key(|(_, candidate)| candidate.last_accessed)
                    .map(|(key, _)| key.clone());
                let Some(candidate) = candidate else {
                    return Err(SnvCacheError::CapacityExceeded);
                };
                if let Some(removed) = sessions.remove(&candidate) {
                    current_total = current_total.saturating_sub(removed.resident_bytes);
                }
            }

            let state = sessions.get_mut(&ticket.session_key).ok_or(SnvCacheError::UnknownLoad)?;
            state.generation = entry.generation;
            state.current = Some(entry.clone());
            state.resident_bytes = entry_bytes;
            state.active_ticket = None;
            state.last_accessed = Instant::now();
            entry
        };

        Ok(entry)
    }

    fn abort_load(&self, ticket: &SnvLoadTicket) -> Result<(), SnvCacheError> {
        let mut sessions = self.lock()?;
        self.prune_expired(&mut sessions, Instant::now());
        let state = sessions.get_mut(&ticket.session_key).ok_or(SnvCacheError::UnknownLoad)?;
        if
            state.active_ticket
                .as_ref()
                .is_some_and(|active| {
                    active.load_id == ticket.load_id && active.attempt == ticket.attempt
                })
        {
            state.active_ticket = None;
            state.last_accessed = Instant::now();
        }
        Ok(())
    }

    fn current(&self, session_key: &str) -> Result<Option<SnvCacheEntry>, SnvCacheError> {
        let mut sessions = self.lock()?;
        self.prune_expired(&mut sessions, Instant::now());
        let Some(state) = sessions.get_mut(session_key) else {
            return Ok(None);
        };
        state.last_accessed = Instant::now();
        Ok(state.current.clone())
    }

    fn clear(&self, session_key: &str) -> Result<(), SnvCacheError> {
        self.lock()?.remove(session_key);
        Ok(())
    }
}

/// Converts one cache entry into the shared transport response after enforcing
/// session ownership.
pub fn current_cache_response(
    cache: &dyn SnvCacheStore,
    session_key: &str,
    user_id: &str
) -> Result<Option<SnvCacheResponse>, SnvCacheAccessError> {
    cache
        .current(session_key)
        .map_err(SnvCacheAccessError::Cache)?
        .map(|entry| {
            if entry.user_id != user_id {
                return Err(SnvCacheAccessError::OwnerMismatch);
            }
            Ok(SnvCacheResponse {
                status: SnvLoadStatus::Loaded,
                load_id: entry.load_id,
                generation: entry.generation,
                patient_ids: entry.patient_ids,
                created_at: entry.created_at.to_string(),
                raw_data: serde_json
                    ::to_value(entry.dataset.raw_data)
                    .map_err(SnvCacheAccessError::Serialization)?,
                variant_map: serde_json
                    ::to_value(entry.dataset.variant_map)
                    .map_err(SnvCacheAccessError::Serialization)?,
            })
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Entities::SnvLoad::SnvLoadTicket;
    use std::thread;

    fn empty_dataset() -> SnvDataset {
        SnvDataset::try_from_raw_data(Default::default()).unwrap()
    }

    fn ticket(cache: &InMemorySnvCache, session: &str, user: &str) -> SnvLoadTicket {
        cache.begin_load(session, user, vec![Uuid::from_u128(1)]).unwrap()
    }

    #[test]
    fn ttl_expires_idle_sessions() {
        let cache = InMemorySnvCache::with_policy(
            CachePolicy::new(Duration::from_millis(5), 16, 1024 * 1024)
        );
        let t = ticket(&cache, "session-a", "user-a");
        cache.publish(t, vec![Uuid::from_u128(1)], empty_dataset()).unwrap();
        thread::sleep(Duration::from_millis(15));
        assert!(cache.current("session-a").unwrap().is_none());
    }

    #[test]
    fn current_refreshes_idle_ttl() {
        let cache = InMemorySnvCache::with_policy(
            CachePolicy::new(Duration::from_millis(20), 16, 1024 * 1024)
        );
        let t = ticket(&cache, "session-a", "user-a");
        cache.publish(t, vec![Uuid::from_u128(1)], empty_dataset()).unwrap();
        thread::sleep(Duration::from_millis(10));
        assert!(cache.current("session-a").unwrap().is_some());
        thread::sleep(Duration::from_millis(15));
        assert!(cache.current("session-a").unwrap().is_some());
    }

    #[test]
    fn max_sessions_evicts_the_least_recently_used_idle_session() {
        let cache = InMemorySnvCache::with_policy(
            CachePolicy::new(Duration::from_secs(60), 2, 1024 * 1024)
        );
        for (session, value) in [
            ("session-a", 1u128),
            ("session-b", 2u128),
        ] {
            let t = ticket(&cache, session, "user");
            cache.publish(t, vec![Uuid::from_u128(value)], empty_dataset()).unwrap();
        }
        assert!(cache.current("session-a").unwrap().is_some());
        let t = ticket(&cache, "session-c", "user");
        cache.publish(t, vec![Uuid::from_u128(3)], empty_dataset()).unwrap();
        assert!(cache.current("session-a").unwrap().is_some());
        assert!(cache.current("session-b").unwrap().is_none());
        assert!(cache.current("session-c").unwrap().is_some());
    }

    #[test]
    fn entry_larger_than_memory_budget_is_rejected() {
        let cache = InMemorySnvCache::with_policy(CachePolicy::new(Duration::from_secs(60), 16, 1));
        let t = ticket(&cache, "session-a", "user-a");
        assert_eq!(
            cache.publish(t, vec![Uuid::from_u128(1)], empty_dataset()),
            Err(SnvCacheError::EntryTooLarge)
        );
    }

    #[test]
    fn active_sessions_are_not_evicted_when_capacity_is_full() {
        let cache = InMemorySnvCache::with_policy(
            CachePolicy::new(Duration::from_secs(60), 1, 1024 * 1024)
        );
        let _t = ticket(&cache, "session-a", "user");
        assert_eq!(
            cache.begin_load("session-b", "user", vec![]),
            Err(SnvCacheError::CapacityExceeded)
        );
    }
}
