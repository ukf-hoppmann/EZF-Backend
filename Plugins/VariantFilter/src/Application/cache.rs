/// In-memory cache implementation for SNV (Single Nucleotide Variant) dataset loading operations.
///
/// This module provides a thread-safe, session-based caching system for managing SNV dataset loads.
/// It tracks load operations through tickets, supports concurrent access via `Mutex`, and maintains
/// generation numbers for cache invalidation.
///
/// # Key Components
///
/// - `SnvCacheEntry`: Represents a cached SNV dataset associated with a session and user.
/// - `SnvLoadTicket`: Token issued when beginning a load, used to track and complete operations.
/// - `InMemorySnvCache`: The main cache implementation using `HashMap` and `Mutex`.
/// - `SnvCacheStore`: Trait defining the cache interface.
///
/// # Error Types
///
/// - `SnvCacheError`: Low-level cache operation errors (poisoned locks, unknown/stale loads, owner mismatches).
/// - `SnvCacheAccessError`: High-level access errors including serialization failures.
///
/// # Workflow
///
/// 1. Begin a load with `begin_load()` to obtain a ticket.
/// 2. Complete the load with `publish()` using the ticket.
/// 3. Retrieve cached data with `current()`.
/// 4. Clear cache with `clear()` or abort pending loads with `abort_load()`.
///
/// # Thread Safety
///
/// All operations are protected by a `Mutex` and enforce session/user ownership verification
/// to ensure data isolation between concurrent sessions.
///
/// # Example
///
/// ```ignore
/// let cache = shared_snv_cache();
/// let ticket = cache.begin_load("session_123", "user_456", vec![])?;
/// let entry = cache.publish(ticket, vec![], dataset)?;
/// let current = cache.current("session_123")?;
/// ```
use crate::{
    Domain::SnvDataset,
    Entities::SnvLoad::{ SnvCacheResponse, SnvLoadStatus, SnvLoadTicket },
};
use chrono::{ NaiveDateTime, Utc };
use std::{ collections::HashMap, sync::{ Mutex, MutexGuard, OnceLock } };
use uuid::Uuid;

static SNV_CACHE: OnceLock<InMemorySnvCache> = OnceLock::new();

pub fn shared_snv_cache() -> &'static InMemorySnvCache {
    SNV_CACHE.get_or_init(InMemorySnvCache::default)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnvCacheError {
    Poisoned,
    UnknownLoad,
    StaleLoad,
    OwnerMismatch,
}

impl std::fmt::Display for SnvCacheError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Poisoned => "SNV cache lock is poisoned",
            Self::UnknownLoad => "SNV load ticket is unknown",
            Self::StaleLoad => "SNV load ticket is stale",
            Self::OwnerMismatch => "SNV load ticket does not match its session owner",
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

#[derive(Debug, Default)]
struct SessionState {
    latest_attempt: u64,
    generation: u64,
    active_ticket: Option<SnvLoadTicket>,
    current: Option<SnvCacheEntry>,
}

#[derive(Debug, Default)]
pub struct InMemorySnvCache {
    sessions: Mutex<HashMap<String, SessionState>>,
}

impl InMemorySnvCache {
    fn lock(&self) -> Result<MutexGuard<'_, HashMap<String, SessionState>>, SnvCacheError> {
        self.sessions.lock().map_err(|_| SnvCacheError::Poisoned)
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
        let state = sessions.entry(session_key.to_owned()).or_default();
        state.latest_attempt = state.latest_attempt.saturating_add(1);
        let ticket = SnvLoadTicket {
            session_key: session_key.to_owned(),
            user_id: user_id.to_owned(),
            patient_ids,
            load_id: Uuid::new_v4(),
            attempt: state.latest_attempt,
        };
        state.active_ticket = Some(ticket.clone());
        Ok(ticket)
    }

    fn publish(
        &self,
        ticket: SnvLoadTicket,
        patient_ids: Vec<Uuid>,
        dataset: SnvDataset
    ) -> Result<SnvCacheEntry, SnvCacheError> {
        let mut sessions = self.lock()?;
        let state = sessions.get_mut(&ticket.session_key).ok_or(SnvCacheError::UnknownLoad)?;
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

        state.generation = state.generation.saturating_add(1);
        let entry = SnvCacheEntry {
            session_key: ticket.session_key,
            user_id: ticket.user_id,
            load_id: ticket.load_id,
            generation: state.generation,
            patient_ids,
            dataset,
            created_at: Utc::now().naive_utc(),
        };
        state.current = Some(entry.clone());
        state.active_ticket = None;
        Ok(entry)
    }

    fn abort_load(&self, ticket: &SnvLoadTicket) -> Result<(), SnvCacheError> {
        let mut sessions = self.lock()?;
        let state = sessions.get_mut(&ticket.session_key).ok_or(SnvCacheError::UnknownLoad)?;
        if
            state.active_ticket
                .as_ref()
                .is_some_and(|active| {
                    active.load_id == ticket.load_id && active.attempt == ticket.attempt
                })
        {
            state.active_ticket = None;
        }
        Ok(())
    }

    fn current(&self, session_key: &str) -> Result<Option<SnvCacheEntry>, SnvCacheError> {
        Ok(
            self
                .lock()?
                .get(session_key)
                .and_then(|state| state.current.clone())
        )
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
