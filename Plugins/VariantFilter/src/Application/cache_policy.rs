//! Shared cache resource policy for the in-process VariantFilter caches.
//!
//! The limits are intentionally configuration-by-environment rather than hard-coded in the
//! cache implementations so production deployments can tune them without rebuilding the plugin.
//! TTL is an **idle TTL**: reads and successful writes refresh the last-access timestamp.
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CachePolicy {
    pub idle_ttl: Duration,
    pub max_sessions: usize,
    pub max_bytes: usize,
}

impl CachePolicy {
    pub const fn new(idle_ttl: Duration, max_sessions: usize, max_bytes: usize) -> Self {
        Self { idle_ttl, max_sessions, max_bytes }
    }

    pub fn from_env(prefix: &str, defaults: Self) -> Self {
        let idle_ttl = Duration::from_secs(
            read_u64(prefix, "TTL_SECS", defaults.idle_ttl.as_secs())
        );
        let max_sessions = read_usize(prefix, "MAX_SESSIONS", defaults.max_sessions);
        let max_bytes = read_usize(prefix, "MAX_BYTES", defaults.max_bytes);

        Self {
            idle_ttl,
            max_sessions: max_sessions.max(1),
            max_bytes: max_bytes.max(1),
        }
    }
}

fn read_u64(prefix: &str, key: &str, default: u64) -> u64 {
    read_string(prefix, key)
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

fn read_usize(prefix: &str, key: &str, default: usize) -> usize {
    read_string(prefix, key)
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

fn read_string(prefix: &str, key: &str) -> Option<String> {
    std::env
        ::var(format!("{prefix}_{key}"))
        .ok()
        .filter(|value| !value.trim().is_empty())
}
