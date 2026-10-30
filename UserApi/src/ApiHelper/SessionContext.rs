//! Shared session-to-plugin lifecycle helpers.
//!
//! `UserApi` owns the raw backend session token. Plugins receive only a stable,
//! opaque digest through `PluginPrincipal::session_id` and lifecycle callbacks.
//! This keeps cookie and identity-provider material inside the static API layer.

use PluginContracts::ApiContract::PluginSessionContext;
use PluginHost::{ Factory, PluginHostInstance::PluginHostInstance };
use base64::{ Engine, engine::general_purpose::URL_SAFE_NO_PAD };
use sha2::{ Digest, Sha256 };

/// Derives the opaque identifier used for all plugin-owned session state.
///
/// The digest is deterministic for the lifetime of a backend session but does
/// not expose the raw cookie value to a plugin.
pub(crate) fn opaque_session_id(session_token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(session_token.as_bytes()))
}

/// Broadcasts a closed-session lifecycle event to all loaded plugins.
///
/// Cleanup is best-effort. Plugin errors and panics are logged and never roll
/// back removal of the backend token. Callbacks are synchronous, so plugin
/// implementations must keep them local and fast.
pub(crate) fn notify_plugins_session_closed(session_token: &str) {
    if session_token.trim().is_empty() {
        return;
    }
    let context = PluginSessionContext::new(opaque_session_id(session_token));
    let report = Factory::notify_session_closed(&context);
    log_session_notification_failures(report.failures);
}

pub(crate) fn notify_plugins_session_closed_with_host(
    plugin_host: &PluginHostInstance,
    session_token: &str
) {
    if session_token.trim().is_empty() {
        return;
    }
    let context = PluginSessionContext::new(opaque_session_id(session_token));
    let report = plugin_host.notify_session_closed(&context);
    log_session_notification_failures(report.failures);
}

fn log_session_notification_failures(
    failures: Vec<PluginHost::PluginHostInstance::PluginSessionNotificationFailure>
) {
    for failure in failures {
        log::warn!(target: crate::LOGGER_TARGET, "Plugin '{}' failed to release state for a closed session ({}): {}", failure.plugin_name, failure.error.code, failure.error.message);
    }
}

#[cfg(test)]
mod tests {
    use super::opaque_session_id;

    #[test]
    fn opaque_session_ids_are_stable_and_do_not_expose_the_token() {
        let token = "opaque-session-token";
        let first = opaque_session_id(token);

        assert_eq!(first, opaque_session_id(token));
        assert_ne!(first, opaque_session_id("other-session-token"));
        assert!(!first.contains(token));
    }
}
