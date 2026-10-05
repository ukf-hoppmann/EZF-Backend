//! Process-wide application configuration access.
//!
//! The configuration value itself lives in `Entities::Data::ConfigCore::MainConfig`.
//! This module only owns the small initialization/access mechanism so API and
//! infrastructure layers do not depend on each other merely to read configuration.

use Entities::Data::ConfigCore::MainConfig;
use std::sync::OnceLock;

/// One-time process configuration storage used during backend startup.
pub mod MainConfigFactory {
    use super::*;

    static INSTANCE: OnceLock<MainConfig> = OnceLock::new();

    /// Initializes the global `MainConfig` instance once.
    ///
    /// Subsequent calls are ignored because application configuration is immutable
    /// for the lifetime of the backend process.
    pub fn create_instance(config: &MainConfig) {
        let _ = INSTANCE.set(config.clone());
    }

    /// Attempts to retrieve the initialized configuration.
    pub fn try_get_config() -> Option<MainConfig> {
        INSTANCE.get().cloned()
    }

    /// Retrieves the initialized configuration or a default configuration when
    /// startup has not populated it yet.
    pub fn get_config() -> MainConfig {
        try_get_config().unwrap_or_default()
    }
}
