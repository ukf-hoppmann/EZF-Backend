//! Process-local application state owned by the API composition root.
//!
//! `AppState` is the only runtime state that API handlers and request guards need to access.
//! Configuration and mutable authentication/session state are injected through this object instead
//! of being read from a process-wide configuration singleton during request handling.
use std::sync::{ atomic::{ AtomicBool, AtomicU64, AtomicUsize, Ordering }, Arc };
use ApplicationConfig::MainConfig;
use UseCases::{ UserIdentity::Application::service::UserService };
use crate::ApiHelper::RequestGuards::AuthenticateManager::AuthService;
use crate::ApiHelper::RequestGuards::CookiePolicy::CookiePolicy;
use rocket::tokio::sync::{ OwnedSemaphorePermit, Semaphore };
use PluginHost::PluginHostInstance::PluginHostInstance;

const DEFAULT_PLUGIN_DISPATCH_CAPACITY: usize = 32;
const MAX_PLUGIN_DISPATCH_CAPACITY: usize = 4096;
const PLUGIN_DISPATCH_CAPACITY_ENV: &str = "EZF_API_PLUGIN_DISPATCH_CAPACITY";

/// Shared process-wide admission gate for calls that are about to enter `spawn_blocking` and
/// dispatch to the plugin host. Rejection is immediate: saturated requests do not create a Tokio
/// blocking task which would only wait to be rejected by the plugin runtime later.
#[derive(Clone)]
pub(crate) struct PluginDispatchGate {
    inner: Arc<PluginDispatchGateInner>,
}

struct PluginDispatchGateInner {
    semaphore: Arc<Semaphore>,
    capacity: usize,
    max_active: AtomicUsize,
    tasks_admitted: AtomicU64,
    tasks_started: AtomicU64,
    tasks_completed: AtomicU64,
    requests_rejected: AtomicU64,
}

/// Owns one API-dispatch admission slot until the blocking plugin call finishes.
pub(crate) struct PluginDispatchPermit {
    semaphore_permit: Option<OwnedSemaphorePermit>,
    inner: Arc<PluginDispatchGateInner>,
    task_started: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PluginDispatchRejection {
    pub capacity: usize,
    pub active: usize,
    pub rejected_total: u64,
    pub tasks_admitted_total: u64,
    pub tasks_started_total: u64,
    pub tasks_completed_total: u64,
    pub max_active: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PluginDispatchSnapshot {
    pub capacity: usize,
    pub active: usize,
    pub max_active: usize,
    pub tasks_admitted: u64,
    pub tasks_started: u64,
    pub tasks_completed: u64,
    pub requests_rejected: u64,
}

impl PluginDispatchGate {
    fn from_environment() -> Self {
        let capacity = std::env
            ::var(PLUGIN_DISPATCH_CAPACITY_ENV)
            .ok()
            .and_then(|raw| raw.trim().parse::<usize>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(DEFAULT_PLUGIN_DISPATCH_CAPACITY)
            .min(MAX_PLUGIN_DISPATCH_CAPACITY);
        Self::with_capacity(capacity)
    }

    fn with_capacity(capacity: usize) -> Self {
        let capacity = capacity.clamp(1, MAX_PLUGIN_DISPATCH_CAPACITY);
        Self {
            inner: Arc::new(PluginDispatchGateInner {
                semaphore: Arc::new(Semaphore::new(capacity)),
                capacity,
                max_active: AtomicUsize::new(0),
                tasks_admitted: AtomicU64::new(0),
                tasks_started: AtomicU64::new(0),
                tasks_completed: AtomicU64::new(0),
                requests_rejected: AtomicU64::new(0),
            }),
        }
    }

    pub(crate) fn try_acquire(&self) -> Result<PluginDispatchPermit, PluginDispatchRejection> {
        let semaphore_permit = match Arc::clone(&self.inner.semaphore).try_acquire_owned() {
            Ok(permit) => permit,
            Err(_) => {
                let rejected_total =
                    self.inner.requests_rejected.fetch_add(1, Ordering::Relaxed) + 1;
                let snapshot = self.snapshot();
                // A semaphore acquisition fails only when every permit is in use. Derive the
                // in-flight value from the semaphore itself to avoid a counter-update race with
                // a task finishing on another thread.
                let active = snapshot.capacity - self.inner.semaphore.available_permits();
                if rejected_total == 1 || rejected_total % 100 == 0 {
                    log::warn!(
                        target: crate::LOGGER_TARGET,
                        "Plugin API dispatch admission rejected: capacity={}, active={}, tasks_admitted={}, tasks_started={}, completed={}, rejected_total={}, max_active={}",
                        snapshot.capacity,
                        active,
                        snapshot.tasks_admitted,
                        snapshot.tasks_started,
                        snapshot.tasks_completed,
                        snapshot.requests_rejected,
                        snapshot.max_active
                    );
                }
                return Err(PluginDispatchRejection {
                    capacity: snapshot.capacity,
                    active,
                    rejected_total,
                    tasks_admitted_total: snapshot.tasks_admitted,
                    tasks_started_total: snapshot.tasks_started,
                    tasks_completed_total: snapshot.tasks_completed,
                    max_active: snapshot.max_active,
                });
            }
        };

        self.inner.tasks_admitted.fetch_add(1, Ordering::Relaxed);
        let in_use = self.inner.capacity - self.inner.semaphore.available_permits();
        update_max(&self.inner.max_active, in_use);

        Ok(PluginDispatchPermit {
            semaphore_permit: Some(semaphore_permit),
            inner: Arc::clone(&self.inner),
            task_started: false,
        })
    }

    pub(crate) fn capacity(&self) -> usize {
        self.inner.capacity
    }

    pub(crate) fn snapshot(&self) -> PluginDispatchSnapshot {
        PluginDispatchSnapshot {
            capacity: self.inner.capacity,
            active: self.inner.capacity - self.inner.semaphore.available_permits(),
            max_active: self.inner.max_active.load(Ordering::Relaxed),
            tasks_admitted: self.inner.tasks_admitted.load(Ordering::Relaxed),
            tasks_started: self.inner.tasks_started.load(Ordering::Relaxed),
            tasks_completed: self.inner.tasks_completed.load(Ordering::Relaxed),
            requests_rejected: self.inner.requests_rejected.load(Ordering::Relaxed),
        }
    }
}

fn update_max(maximum: &AtomicUsize, candidate: usize) {
    let mut observed = maximum.load(Ordering::Relaxed);
    while candidate > observed {
        match
            maximum.compare_exchange_weak(observed, candidate, Ordering::Relaxed, Ordering::Relaxed)
        {
            Ok(_) => {
                break;
            }
            Err(actual) => {
                observed = actual;
            }
        }
    }
}

impl PluginDispatchRejection {
    /// Stable diagnostic format consumed by the performance-test harness. The public error code
    /// and message stay the same as PluginHost overload responses; this detail identifies which
    /// admission layer rejected the request and carries a cumulative snapshot for load testing.
    pub(crate) fn detailed_message(self) -> String {
        format!(
            "api-dispatch-gate: capacity={} active={} rejected_total={} tasks_admitted_total={} tasks_started_total={} tasks_completed_total={} max_active={}",
            self.capacity,
            self.active,
            self.rejected_total,
            self.tasks_admitted_total,
            self.tasks_started_total,
            self.tasks_completed_total,
            self.max_active
        )
    }
}

impl PluginDispatchPermit {
    /// Count the task only after Tokio actually begins executing the blocking closure.
    pub(crate) fn mark_task_started(&mut self) {
        if !self.task_started {
            self.inner.tasks_started.fetch_add(1, Ordering::Relaxed);
            self.task_started = true;
        }
    }
}

impl Drop for PluginDispatchPermit {
    fn drop(&mut self) {
        // Release the semaphore slot before taking a statistics snapshot so active reflects the
        // actual admission state, rather than the brief interval inside this destructor.
        drop(self.semaphore_permit.take());
        if self.task_started {
            let completed = self.inner.tasks_completed.fetch_add(1, Ordering::Relaxed) + 1;
            if completed % 100 == 0 {
                let snapshot = PluginDispatchSnapshot {
                    capacity: self.inner.capacity,
                    active: self.inner.capacity - self.inner.semaphore.available_permits(),
                    max_active: self.inner.max_active.load(Ordering::Relaxed),
                    tasks_admitted: self.inner.tasks_admitted.load(Ordering::Relaxed),
                    tasks_started: self.inner.tasks_started.load(Ordering::Relaxed),
                    tasks_completed: completed,
                    requests_rejected: self.inner.requests_rejected.load(Ordering::Relaxed),
                };
                log::info!(
                    target: crate::LOGGER_TARGET,
                    "Plugin API dispatch stats: capacity={}, active={}, tasks_admitted={}, tasks_started={}, completed={}, rejected_total={}, max_active={}",
                    snapshot.capacity,
                    snapshot.active,
                    snapshot.tasks_admitted,
                    snapshot.tasks_started,
                    snapshot.tasks_completed,
                    snapshot.requests_rejected,
                    snapshot.max_active
                );
            }
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    config: Arc<MainConfig>,
    user_service: UserService,
    auth: Arc<AuthService>,
    cookie_policy: CookiePolicy,
    shutting_down: Arc<AtomicBool>,
    plugin_dispatch: PluginDispatchGate,
    plugin_host: Arc<PluginHostInstance>,
}

impl AppState {
    /// Compatibility constructor for existing tests/integrations that still use Factory.
    #[deprecated(note = "construct AppState with from_shared_config_with_plugin_host")]
    pub fn new(config: MainConfig, user_service: UserService) -> Self {
        #[allow(deprecated)]
        let plugin_host = PluginHost::Factory::shared_instance();
        Self::from_shared_config_with_plugin_host(Arc::new(config), user_service, plugin_host)
    }

    /// Compatibility constructor for existing tests/integrations that still use Factory.
    #[deprecated(note = "use from_shared_config_with_plugin_host")]
    pub fn from_shared_config(config: Arc<MainConfig>, user_service: UserService) -> Self {
        #[allow(deprecated)]
        let plugin_host = PluginHost::Factory::shared_instance();
        Self::from_shared_config_with_plugin_host(config, user_service, plugin_host)
    }

    /// Preferred constructor: the composition root owns and injects one explicit host instance.
    pub fn from_shared_config_with_plugin_host(
        config: Arc<MainConfig>,
        user_service: UserService,
        plugin_host: Arc<PluginHostInstance>
    ) -> Self {
        let cookie_policy = CookiePolicy::from_config(config.as_ref());
        let auth = Arc::new(
            AuthService::new_with_plugin_host(
                Arc::clone(&config),
                cookie_policy.clone(),
                Arc::clone(&plugin_host)
            )
        );

        Self {
            config,
            user_service,
            auth,
            cookie_policy,
            shutting_down: Arc::new(AtomicBool::new(false)),
            plugin_dispatch: PluginDispatchGate::from_environment(),
            plugin_host,
        }
    }

    pub(crate) fn plugin_host(&self) -> &Arc<PluginHostInstance> {
        &self.plugin_host
    }

    pub(crate) fn config(&self) -> &MainConfig {
        self.config.as_ref()
    }

    pub(crate) fn user_service(&self) -> &UserService {
        &self.user_service
    }

    pub(crate) fn auth(&self) -> &AuthService {
        self.auth.as_ref()
    }

    pub(crate) fn cookie_policy(&self) -> &CookiePolicy {
        &self.cookie_policy
    }

    pub(crate) fn try_acquire_plugin_dispatch(
        &self
    ) -> Result<PluginDispatchPermit, PluginDispatchRejection> {
        self.plugin_dispatch.try_acquire()
    }

    pub(crate) fn plugin_dispatch_capacity(&self) -> usize {
        self.plugin_dispatch.capacity()
    }

    /// Emit a time-weighted dispatch-gate sample for opt-in performance investigations.
    pub(crate) fn log_plugin_dispatch_snapshot(&self) {
        let snapshot = self.plugin_dispatch.snapshot();
        let utilization_pct = if snapshot.capacity == 0 {
            0.0
        } else {
            ((snapshot.active as f64) * 100.0) / (snapshot.capacity as f64)
        };
        log::info!(
            target: crate::LOGGER_TARGET,
            "API_DISPATCH_SNAPSHOT stage=snapshot capacity={} active={} available={} utilization_pct={:.2} max_active={} tasks_admitted={} tasks_started={} tasks_completed={} rejected_total={}",
            snapshot.capacity,
            snapshot.active,
            snapshot.capacity.saturating_sub(snapshot.active),
            utilization_pct,
            snapshot.max_active,
            snapshot.tasks_admitted,
            snapshot.tasks_started,
            snapshot.tasks_completed,
            snapshot.requests_rejected,
        );
    }

    pub(crate) fn mark_shutting_down(&self) {
        self.shutting_down.store(true, Ordering::Release);
        let snapshot = self.plugin_dispatch.snapshot();
        log::info!(
            target: crate::LOGGER_TARGET,
            "Final plugin API dispatch stats: capacity={}, active={}, tasks_admitted={}, tasks_started={}, completed={}, rejected_total={}, max_active={}",
            snapshot.capacity,
            snapshot.active,
            snapshot.tasks_admitted,
            snapshot.tasks_started,
            snapshot.tasks_completed,
            snapshot.requests_rejected,
            snapshot.max_active
        );
    }

    pub(crate) fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::Acquire)
    }

    pub(crate) fn deployment_path(&self) -> std::path::PathBuf {
        let mut path = std::path::PathBuf::from(ApplicationConfig::home_dir());
        path.push(&self.config().deploymentlocation);
        path
    }
}

#[cfg(test)]
mod plugin_dispatch_tests {
    use super::*;

    #[test]
    fn api_dispatch_gate_rejects_immediately_when_capacity_is_full() {
        let gate = PluginDispatchGate::with_capacity(1);
        let permit = gate.try_acquire().expect("first request should be admitted");

        let rejected = match gate.try_acquire() {
            Err(rejected) => rejected,
            Ok(_permit) => panic!("second request must be rejected without waiting"),
        };
        assert_eq!(rejected.capacity, 1);
        assert_eq!(rejected.active, 1);
        assert_eq!(rejected.rejected_total, 1);
        assert_eq!(gate.snapshot().active, 1);

        drop(permit);
        assert!(
            gate.try_acquire().is_ok(),
            "slot should be reusable after the first request completes"
        );
    }

    #[test]
    fn api_dispatch_gate_counts_started_tasks_and_tracks_peak_concurrency() {
        let gate = PluginDispatchGate::with_capacity(2);
        let mut first = gate.try_acquire().unwrap();
        let mut second = gate.try_acquire().unwrap();
        first.mark_task_started();
        second.mark_task_started();

        let snapshot = gate.snapshot();
        assert_eq!(snapshot.capacity, 2);
        assert_eq!(snapshot.active, 2);
        assert_eq!(snapshot.max_active, 2);
        assert_eq!(snapshot.tasks_admitted, 2);
        assert_eq!(snapshot.tasks_started, 2);

        drop(first);
        drop(second);
        let snapshot = gate.snapshot();
        assert_eq!(snapshot.active, 0);
        assert_eq!(snapshot.tasks_completed, 2);
    }
}
