//! Opt-in, structured timing diagnostics for performance/load-test runs.
//!
//! Timing output is disabled by default. Set `EZF_API_TIMING=1` before starting the backend
//! to enable request-phase and dispatcher snapshots; the load-test wrapper sets this together
//! with `EZF_DB_TIMING=1`.

use std::sync::OnceLock;

static ENABLED: OnceLock<bool> = OnceLock::new();

pub(crate) fn enabled() -> bool {
    *ENABLED.get_or_init(|| {
        let raw = std::env::var("EZF_API_TIMING").unwrap_or_default();
        let enabled = matches!(raw.trim(), "1" | "true" | "yes" | "on");
        log::info!(
            target: crate::LOGGER_TARGET,
            "API_TIMING_CONFIG component=UserApi enabled={} env_present={}",
            enabled,
            !raw.is_empty(),
        );
        enabled
    })
}
