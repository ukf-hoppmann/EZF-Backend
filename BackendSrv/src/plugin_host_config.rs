//! Backend-side translation of deployment environment into an explicit plugin-host config.
//!
//! This is deliberately outside `PluginHost`: the runtime receives typed values and does not
//! interpret EZF deployment environment-variable conventions.

use PluginHost::PluginHostInstance::{
    PluginExecutorSelection,
    PluginHostConfig,
    PluginRuntimeConfig,
    ProcessExecutorConfig,
    SandboxProfile,
};
use std::{ collections::BTreeMap, env, path::PathBuf, time::Duration };

const MAX_PLUGIN_TIMEOUT_MS: u64 = 10 * 60 * 1_000;
const MAX_PLUGIN_WORKER_THREADS: usize = 128;
const MAX_PLUGIN_PROCESS_WORKERS: usize = 16;
const MAX_PLUGIN_PROCESS_CAPABILITY_REQUESTS_PER_CALL: usize = 16_384;
const MAX_PLUGIN_CONCURRENT_CALLS: usize = 4_096;
const MAX_PLUGIN_QUEUE_CAPACITY: usize = 4_096;

pub(crate) fn from_environment() -> Result<PluginHostConfig, String> {
    let plugin_root = env
        ::var_os("EZF_PLUGIN_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(ApplicationConfig::plugin_root_dir()));

    let executor = match env::var("EZF_PLUGIN_EXECUTOR") {
        Ok(value) if value.eq_ignore_ascii_case("process") => PluginExecutorSelection::Process,
        Ok(value) if
            value.eq_ignore_ascii_case("in_process") ||
            value.eq_ignore_ascii_case("inprocess")
        => {
            PluginExecutorSelection::InProcess
        }
        Ok(value) if value.trim().is_empty() => PluginExecutorSelection::InProcess,
        Ok(value) => {
            return Err(format!("unsupported EZF_PLUGIN_EXECUTOR value '{value}'"));
        }
        Err(env::VarError::NotPresent) => PluginExecutorSelection::InProcess,
        Err(error) => {
            return Err(format!("could not read EZF_PLUGIN_EXECUTOR: {error}"));
        }
    };

    let runtime = runtime_config_from_environment();
    let process_executor = if executor == PluginExecutorSelection::Process {
        let mut config = process_executor_config_from_environment()?;
        config.max_worker_count = Some(
            bounded_usize(
                "EZF_PLUGIN_PROCESS_MAX_WORKERS",
                runtime.process_worker_count,
                MAX_PLUGIN_PROCESS_WORKERS
            )
        );
        config.scale_up_in_flight_per_worker = bounded_usize(
            "EZF_PLUGIN_PROCESS_SCALE_UP_IN_FLIGHT_PER_WORKER",
            config.scale_up_in_flight_per_worker,
            64
        ).max(1);
        config.scale_up_cooldown = duration_ms(
            "EZF_PLUGIN_PROCESS_SCALE_UP_COOLDOWN_MS",
            config.scale_up_cooldown,
            100,
            600_000
        );
        config.scale_down_cooldown = duration_ms(
            "EZF_PLUGIN_PROCESS_SCALE_DOWN_COOLDOWN_MS",
            config.scale_down_cooldown,
            100,
            600_000
        );
        config.scale_down_idle_after = duration_ms(
            "EZF_PLUGIN_PROCESS_SCALE_DOWN_IDLE_MS",
            config.scale_down_idle_after,
            1_000,
            86_400_000
        );
        config.supervisor_poll_interval = duration_ms(
            "EZF_PLUGIN_PROCESS_SUPERVISOR_INTERVAL_MS",
            config.supervisor_poll_interval,
            50,
            10_000
        );
        config.restart_backoff_initial = duration_ms(
            "EZF_PLUGIN_PROCESS_RESTART_BACKOFF_INITIAL_MS",
            config.restart_backoff_initial,
            100,
            60_000
        );
        config.restart_backoff_max = duration_ms(
            "EZF_PLUGIN_PROCESS_RESTART_BACKOFF_MAX_MS",
            config.restart_backoff_max,
            100,
            600_000
        );
        config.validate()?;
        if
            config.max_worker_count.unwrap_or(runtime.process_worker_count) <
            runtime.process_worker_count
        {
            return Err(
                format!(
                    "EZF_PLUGIN_PROCESS_MAX_WORKERS ({}) must be >= EZF_PLUGIN_PROCESS_WORKERS ({})",
                    config.max_worker_count.unwrap_or(runtime.process_worker_count),
                    runtime.process_worker_count
                )
            );
        }
        config
    } else {
        ProcessExecutorConfig::default()
    };

    Ok(PluginHostConfig {
        plugin_root,
        runtime,
        executor,
        process_executor,
    })
}

fn runtime_config_from_environment() -> PluginRuntimeConfig {
    let defaults = PluginRuntimeConfig::default();
    PluginRuntimeConfig {
        call_timeout: duration_ms(
            "EZF_PLUGIN_CALL_TIMEOUT_MS",
            defaults.call_timeout,
            1,
            MAX_PLUGIN_TIMEOUT_MS
        ),
        unload_timeout: duration_ms(
            "EZF_PLUGIN_UNLOAD_TIMEOUT_MS",
            defaults.unload_timeout,
            1,
            MAX_PLUGIN_TIMEOUT_MS
        ),
        lifecycle_timeout: duration_ms(
            "EZF_PLUGIN_LIFECYCLE_TIMEOUT_MS",
            defaults.lifecycle_timeout,
            1,
            MAX_PLUGIN_TIMEOUT_MS
        ),
        worker_threads: bounded_usize(
            "EZF_PLUGIN_WORKER_THREADS",
            defaults.worker_threads,
            MAX_PLUGIN_WORKER_THREADS
        ),
        process_worker_count: bounded_usize(
            "EZF_PLUGIN_PROCESS_WORKERS",
            defaults.process_worker_count,
            MAX_PLUGIN_PROCESS_WORKERS
        ),
        max_concurrent_calls: bounded_usize(
            "EZF_PLUGIN_MAX_CONCURRENT_CALLS",
            defaults.max_concurrent_calls,
            MAX_PLUGIN_CONCURRENT_CALLS
        ),
        queue_capacity: bounded_usize(
            "EZF_PLUGIN_QUEUE_CAPACITY",
            defaults.queue_capacity,
            MAX_PLUGIN_QUEUE_CAPACITY
        ),
    }
}

fn process_executor_config_from_environment() -> Result<ProcessExecutorConfig, String> {
    let mut config = ProcessExecutorConfig::default();
    config.worker_binary = env::var_os("EZF_PLUGIN_WORKER_PATH").map(PathBuf::from);
    config.cancellation_grace = duration_ms(
        "EZF_PLUGIN_PROCESS_CANCEL_GRACE_MS",
        Duration::from_millis(500),
        10,
        30_000
    );
    config.shutdown_timeout = duration_ms(
        "EZF_PLUGIN_PROCESS_SHUTDOWN_TIMEOUT_MS",
        Duration::from_secs(2),
        100,
        15_000
    );
    config.max_capability_requests_per_call = bounded_usize(
        "EZF_PLUGIN_PROCESS_MAX_CAPABILITY_REQUESTS_PER_CALL",
        config.max_capability_requests_per_call as usize,
        MAX_PLUGIN_PROCESS_CAPABILITY_REQUESTS_PER_CALL
    ) as u32;

    if let Some(raw) = env::var_os("EZF_PLUGIN_SANDBOX_PROFILES") {
        config.sandbox.require_per_plugin_profile = true;
        let raw = raw.to_string_lossy();
        let profiles: BTreeMap<String, String> = serde_json
            ::from_str(raw.as_ref())
            .map_err(|error| format!("EZF_PLUGIN_SANDBOX_PROFILES is invalid JSON: {error}"))?;
        for (path, value) in profiles {
            let profile = parse_sandbox_profile(&value).ok_or_else(|| {
                format!("unsupported sandbox profile '{value}' for plugin path '{path}'")
            })?;
            let path = PathBuf::from(path);
            if !path.is_absolute() {
                return Err(format!("sandbox profile path must be absolute: {}", path.display()));
            }
            config.sandbox.profiles_by_plugin.insert(path, profile);
        }
    } else if let Ok(value) = env::var("EZF_PLUGIN_SANDBOX_PROFILE") {
        config.sandbox.default_profile = Some(
            parse_sandbox_profile(&value).ok_or_else(|| {
                format!("unsupported EZF_PLUGIN_SANDBOX_PROFILE value '{value}'")
            })?
        );
    }

    config.sandbox.extra_read_paths = env_paths("EZF_PLUGIN_SANDBOX_READ_PATHS");
    config.sandbox.library_paths = env_paths("EZF_PLUGIN_SANDBOX_LIBRARY_PATHS");
    config.sandbox.datasource_egress_policy_acknowledged = env
        ::var("EZF_PLUGIN_DATASOURCE_EGRESS_POLICY")
        .ok()
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("externally-enforced"));

    if let Some(raw) = env::var_os("EZF_PLUGIN_DATASOURCE_ALLOWED_TCP_PORTS") {
        let raw = raw.to_string_lossy();
        let mut ports = Vec::new();
        for value in raw
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty()) {
            let port = value
                .parse::<u16>()
                .map_err(|_| {
                    format!("invalid TCP port '{value}' in EZF_PLUGIN_DATASOURCE_ALLOWED_TCP_PORTS")
                })?;
            if port == 0 {
                return Err(
                    "TCP port 0 is not allowed in EZF_PLUGIN_DATASOURCE_ALLOWED_TCP_PORTS".to_owned()
                );
            }
            ports.push(port);
        }
        config.sandbox.datasource_tcp_ports = ports;
    }

    config.sandbox.allow_unconfined = env_bool("EZF_PLUGIN_ALLOW_UNCONFINED");

    if let Some(raw) = env::var("EZF_PLUGIN_WORKER_ENV_ALLOWLIST").ok() {
        for name in raw
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty()) {
            if let Some(value) = env::var_os(name) {
                config.worker_environment.variables.insert(name.to_owned(), value);
            }
        }
    }

    Ok(config)
}

fn parse_sandbox_profile(value: &str) -> Option<SandboxProfile> {
    match value.trim().to_ascii_lowercase().as_str() {
        "domain_plugin" | "domain" => Some(SandboxProfile::DomainPlugin),
        "data_source_plugin" | "datasource" | "data_source" =>
            Some(SandboxProfile::DataSourcePlugin),
        "development_unconfined" | "unconfined" => Some(SandboxProfile::DevelopmentUnconfined),
        _ => None,
    }
}

fn env_paths(name: &str) -> Vec<PathBuf> {
    env::var_os(name)
        .map(|value|
            env
                ::split_paths(&value)
                .filter(|path| !path.as_os_str().is_empty())
                .collect()
        )
        .unwrap_or_default()
}

fn env_bool(name: &str) -> bool {
    env::var(name)
        .ok()
        .is_some_and(|value| {
            matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes")
        })
}

fn duration_ms(name: &str, default: Duration, minimum: u64, maximum: u64) -> Duration {
    let millis = env
        ::var(name)
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .unwrap_or_else(|| default.as_millis().min(u64::MAX as u128) as u64)
        .clamp(minimum, maximum);
    Duration::from_millis(millis)
}

fn bounded_usize(name: &str, default: usize, maximum: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|raw| raw.trim().parse::<usize>().ok())
        .unwrap_or(default)
        .clamp(1, maximum)
}

#[cfg(test)]
mod tests {
    use super::parse_sandbox_profile;
    use PluginHost::PluginHostInstance::SandboxProfile;

    #[test]
    fn parses_all_supported_sandbox_profiles() {
        assert_eq!(parse_sandbox_profile("domain"), Some(SandboxProfile::DomainPlugin));
        assert_eq!(parse_sandbox_profile("datasource"), Some(SandboxProfile::DataSourcePlugin));
        assert_eq!(
            parse_sandbox_profile("unconfined"),
            Some(SandboxProfile::DevelopmentUnconfined)
        );
        assert_eq!(parse_sandbox_profile("unexpected"), None);
    }
}
