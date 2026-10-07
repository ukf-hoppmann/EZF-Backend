//! Process-local application state owned by the API composition root.
//!
//! `AppState` is the only runtime state that API handlers and request guards need to access.
//! Configuration and mutable authentication/session state are injected through this object instead
//! of being read from a process-wide configuration singleton during request handling.
use std::sync::{ atomic::{ AtomicBool, Ordering }, Arc };
use ApplicationConfig::MainConfig;
use UseCases::{
    PatientManager::Application::service::PatientManagerService,
    UserIdentity::Application::service::UserService,
};
use crate::ApiHelper::RequestGuards::AuthenticateManager::AuthService;
use crate::ApiHelper::RequestGuards::CookiePolicy::CookiePolicy;

#[derive(Clone)]
pub struct AppState {
    config: Arc<MainConfig>,
    user_service: UserService,
    patient_manager: PatientManagerService,
    auth: Arc<AuthService>,
    cookie_policy: CookiePolicy,
    shutting_down: Arc<AtomicBool>,
}

impl AppState {
    pub fn new(
        config: MainConfig,
        user_service: UserService,
        patient_manager: PatientManagerService
    ) -> Self {
        Self::from_shared_config(Arc::new(config), user_service, patient_manager)
    }

    pub fn from_shared_config(
        config: Arc<MainConfig>,
        user_service: UserService,
        patient_manager: PatientManagerService
    ) -> Self {
        let cookie_policy = CookiePolicy::from_config(config.as_ref());
        let auth = Arc::new(AuthService::new(Arc::clone(&config), cookie_policy.clone()));

        Self {
            config,
            user_service,
            patient_manager,
            auth,
            cookie_policy,
            shutting_down: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn config(&self) -> &MainConfig {
        self.config.as_ref()
    }

    pub(crate) fn patient_manager(&self) -> &PatientManagerService {
        &self.patient_manager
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

    pub(crate) fn mark_shutting_down(&self) {
        self.shutting_down.store(true, Ordering::Release);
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
