//! Application-level orchestration of the plugin host lifecycle.
//!
//! BackendSrv is the composition root and owns the one host instance shared by API and CLI
//! operations. UserApi may inspect the loaded catalog and runtime readiness, but it does not load
//! or unload plugins. All plugin cleanup is performed here after the API thread (if any) exits.

use PluginHost::PluginHostInstance::{ PluginHostInstance, PluginLoadPolicy, PluginLoadReport };

/// Loads Domain plugins from the configured plugin root.
///
/// CLI operations and API startup use the same host-owned discovery path so loading policy does
/// not drift between entry points.
pub(crate) fn load_domain_plugins(
    plugin_host: &PluginHostInstance
) -> Result<PluginLoadReport, String> {
    let plugin_path = plugin_host.config().plugin_root.to_string_lossy().into_owned();
    plugin_host
        .load_plugins_with_policy_and_config(
            &plugin_path,
            PluginLoadPolicy::optional_all(),
            plugin_host.config().runtime
        )
        .map_err(|error| format!("Domain plugin loading failed: {error}"))
}

/// Loads configured DataSource plugins and returns the number newly registered.
pub(crate) fn load_database_plugins(plugin_host: &PluginHostInstance) -> Result<usize, String> {
    plugin_host
        .load_database_plugins_with_config(plugin_host.config().runtime)
        .map_err(|error| format!("DataSource plugin loading failed: {error}"))
}

/// Ensures that a CLI operation has a DataSource plugin available.
pub(crate) fn ensure_database_plugin_for_cli(
    plugin_host: &PluginHostInstance,
    operation: &str
) -> Result<usize, String> {
    let loaded = load_database_plugins(plugin_host).map_err(|error|
        format!("failed to load database plugin for {operation}: {error}")
    )?;

    plugin_host
        .with_database_plugin(|_| ())
        .map_err(|error|
            format!("no usable database data-source plugin for {operation}: {error}")
        )?;

    Ok(loaded)
}

/// Loads the plugin set required by API mode before UserApi builds its routes or starts Rocket.
///
/// The database connection itself is deliberately not probed here. The API `/readyz` endpoint
/// remains responsible for live connectivity checks, while the presence of exactly one loaded
/// DataSource plugin is a static composition requirement.
pub(crate) fn load_api_plugins(plugin_host: &PluginHostInstance) -> Result<(), String> {
    let runtime_config = plugin_host.config().runtime;

    // Register the DataSource provider before its Domain dependants. Shutdown order is still
    // derived from manifest kind, so it remains correct when a plugin was loaded by an earlier CLI action.
    let (database_plugins_loaded, database_load_error) = match load_database_plugins(plugin_host) {
        Ok(loaded) => (loaded, None),
        Err(error) => {
            log::error!(target: crate::LOGGER_TARGET, "Database plugin startup load failed: {}", error);
            (0, Some(error))
        }
    };

    if let Err(error) = plugin_host.with_database_plugin(|_| ()) {
        let detail = database_load_error
            .as_deref()
            .map(|load_error| format!("; plugin loader error: {load_error}"))
            .unwrap_or_default();
        return Err(format!("database plugin initialization failed: {error}{detail}"));
    }

    if let Some(error) = database_load_error {
        log::warn!(
            target: crate::LOGGER_TARGET,
            "Database plugin loader reported a non-fatal error while a DataSource plugin remains available: {}",
            error
        );
    }

    let plugin_report = load_domain_plugins(plugin_host).map_err(|error|
        format!("API plugin startup load failed: {error}")
    )?;

    let process_worker_max_count = plugin_host
        .config()
        .process_executor.max_worker_count.unwrap_or(runtime_config.process_worker_count);
    log::info!(
        target: crate::LOGGER_TARGET,
        "{}",
        format!(
            "Plugin startup completed: api_loaded={}, database_loaded={}, skipped={}, optional_failures={}, api_readiness=pending, database_probe=deferred_to_readyz, call_timeout={:?}, unload_timeout={:?}, worker_threads={}, process_worker_min_count={}, process_worker_max_count={}, max_concurrent_calls={}, queue_capacity={}",
            plugin_report.loaded_count(),
            database_plugins_loaded,
            plugin_report.skipped_already_loaded.len(),
            plugin_report.failure_count(),
            runtime_config.call_timeout,
            runtime_config.unload_timeout,
            runtime_config.worker_threads,
            runtime_config.process_worker_count,
            process_worker_max_count,
            runtime_config.max_concurrent_calls,
            runtime_config.queue_capacity
        )
    );

    Ok(())
}

/// Unloads every plugin owned by this backend execution in dependency-aware shutdown order.
///
/// This is the single application-level cleanup path for API and CLI execution. Every plugin is
/// attempted even if an earlier unload fails, so a failed dependant does not prevent attempts to
/// stop the remaining providers or independent plugins.
pub(crate) fn shutdown_plugin_host(plugin_host: &PluginHostInstance) -> Result<(), String> {
    let health = plugin_host.plugin_health();
    let process_workers = health
        .iter()
        .map(|plugin| plugin.live_worker_process_count)
        .sum::<usize>();
    let configured_process_workers = health
        .iter()
        .map(|plugin| plugin.worker_process_count)
        .sum::<usize>();

    let plugin_ids = plugin_host.loaded_plugin_ids_in_shutdown_order();
    if plugin_ids.is_empty() {
        log::debug!(target: crate::LOGGER_TARGET, "PLUGIN_HOST_SHUTDOWN_SKIP reason=no_registered_plugins");
        return Ok(());
    }

    log::info!(
        target: crate::LOGGER_TARGET,
        "PLUGIN_HOST_SHUTDOWN_BEGIN registered_plugins={} live_process_workers={} configured_process_workers={}",
        plugin_ids.len(),
        process_workers,
        configured_process_workers,
    );
    for plugin in &health {
        for (worker_index, worker_pid) in plugin.worker_pids.iter().enumerate() {
            log::info!(
                target: crate::LOGGER_TARGET,
                "PLUGIN_WORKER_SHUTDOWN_BEGIN component={} executor={} worker_index={} worker_pid={} live_workers={} configured_workers={} state={:?}",
                plugin.name,
                plugin.executor.as_str(),
                worker_index,
                worker_pid,
                plugin.live_worker_process_count,
                plugin.worker_process_count,
                plugin.state,
            );
        }
    }

    let result = unload_plugins_in_order(plugin_ids, |id| {
        log::info!(target: crate::LOGGER_TARGET, "PLUGIN_UNLOAD_BEGIN plugin_id={}", id);
        match plugin_host.unload_plugin(id) {
            Ok(()) => {
                log::info!(target: crate::LOGGER_TARGET, "PLUGIN_UNLOAD_COMPLETE plugin_id={}", id);
                Ok(())
            }
            Err(error) => {
                log::error!(target: crate::LOGGER_TARGET, "PLUGIN_UNLOAD_FAILURE plugin_id={} error={}", id, error);
                Err(error)
            }
        }
    });

    match &result {
        Ok(()) => log::info!(target: crate::LOGGER_TARGET, "PLUGIN_HOST_SHUTDOWN_COMPLETE"),
        Err(error) =>
            log::error!(target: crate::LOGGER_TARGET, "PLUGIN_HOST_SHUTDOWN_INCOMPLETE errors={}", error),
    }
    result
}

fn unload_plugins_in_order<E: std::fmt::Display>(
    plugin_ids: Vec<i64>,
    mut unload: impl FnMut(i64) -> Result<(), E>
) -> Result<(), String> {
    let mut failures = Vec::new();
    for id in plugin_ids {
        if let Err(error) = unload(id) {
            failures.push(format!("plugin id {id}: {error}"));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::unload_plugins_in_order;

    #[test]
    fn shutdown_follows_host_order_and_attempts_every_plugin() {
        let mut attempted = Vec::new();
        let result = unload_plugins_in_order(vec![12, 11, 10], |id| {
            attempted.push(id);
            if id == 11 {
                Err("fixture unload failure")
            } else {
                Ok(())
            }
        });

        assert_eq!(attempted, vec![12, 11, 10]);
        assert_eq!(result.unwrap_err(), "plugin id 11: fixture unload failure");
    }

    #[test]
    fn shutdown_with_no_plugins_is_a_successful_noop() {
        let mut attempted = Vec::new();
        let result = unload_plugins_in_order(Vec::new(), |id| {
            attempted.push(id);
            Ok::<(), &'static str>(())
        });

        assert!(result.is_ok());
        assert!(attempted.is_empty());
    }
}
