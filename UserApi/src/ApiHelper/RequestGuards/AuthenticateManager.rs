//! Authentication service and server-side session store.
//!
//! Request-time authentication state is owned by `AppState` through `AuthService`.
//! Configuration is injected through `Arc<MainConfig>` and session/refresh state lives in a
//! dedicated `SessionStore`; no process-wide authentication singleton is used.
use base64::Engine;
use chrono::Utc;
use dyn_fmt::AsStrFormatExt;
use jsonwebtoken::{ errors::ErrorKind, TokenData };
use rocket::{ http::Cookie, tokio::sync::Mutex as AsyncMutex };
use serde::Deserialize;
use serde_json::Value;
use std::{ collections::HashMap, env, path::PathBuf, sync::{ Arc, Mutex, RwLock }, time::Instant };
use PluginHost::PluginHostInstance::PluginHostInstance;
use uuid::Uuid;
use rand::TryRngCore;
use reqwest::header::{ HeaderValue, AUTHORIZATION, CONTENT_TYPE };
use ApplicationConfig::MainConfig;
use UseCases::{ UserIdentity::{ Application::service::UserService, Domain::UserCore::UserCore } };
use crate::ApiHelper::{
    BackendEventHub::BackendEventHub,
    Http::SecureHttpFactory::ReusableHttpClientPool,
    PerformanceTiming,
    RequestGuards::{
        AuthError,
        AuthHelper::AuthHelper::{ self, TokenResponse },
        CookiePolicy::CookiePolicy,
        IdentitySource,
        NetworkResponse::NetworkResponse,
        OidcVerifier::OidcVerifier,
        get_oi_endpoint,
    },
    SessionContext::notify_plugins_session_closed_with_host,
};
use crate::ApiHelper::Http::AUTHORIZATION_BEARER_HEADER;

const DEFAULT_REFRESH_SKEW_SECONDS: i64 = 60;
const REFRESH_RETRY_BACKOFF_SECONDS: i64 = 5;
const USERINFO_CLIENT_REUSE_ENV: &str = "EZF_USERINFO_CLIENT_REUSE";
const REFRESH_SKEW_SECONDS_ENV: &str = "EZFBACKEND_REFRESH_SKEW_SECONDS";

fn refresh_skew_seconds() -> i64 {
    env::var(REFRESH_SKEW_SECONDS_ENV)
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(DEFAULT_REFRESH_SKEW_SECONDS)
}

#[derive(Default, Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInfo {
    pub sub: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
}

#[derive(Default, Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LdapToken {
    #[serde(rename = "access_token")]
    pub access_token: String,
    #[serde(rename = "expires_in")]
    pub expires_in: i64,
    #[serde(rename = "refresh_expires_in")]
    pub refresh_expires_in: i64,
    #[serde(rename = "refresh_token")]
    pub refresh_token: String,
    #[serde(rename = "token_type")]
    pub token_type: String,
    #[serde(rename = "id_token")]
    pub id_token: String,
    #[serde(rename = "not-before-policy")]
    pub not_before_policy: i64,
    pub scope: String,
    #[serde(rename = "refresh_token_expires_in")]
    pub refresh_token_expires_in: i64,
    pub resource: String,
    pub access_token_expiration: i64,
}

#[derive(Debug, Clone)]
struct StoredToken {
    resource: String,
    id_token: String,
    identity_source: IdentitySource,
    keycloak_access_token: String,
    refresh_token: Option<String>,
    /// Expiry from the JWT claims of the identity token returned by the configured identity source.
    /// This may differ from the Keycloak access-token lifetime (notably for a brokered LDAP/ADFS identity).
    identity_token_expires_at: Option<i64>,
    access_token_expires_at: Option<i64>,
    refresh_token_expires_at: Option<i64>,
    refresh_retry_after: Option<i64>,
    session_expires_at: i64,
}

/// A secret-free snapshot for diagnosing refresh decisions. Values are relative durations;
/// raw tokens and session identifiers are deliberately never included in logs.
#[derive(Debug, Clone)]
struct TokenTtlSnapshot {
    identity_source: IdentitySource,
    identity_token_remaining_seconds: Option<i64>,
    access_token_remaining_seconds: Option<i64>,
    refresh_token_remaining_seconds: Option<i64>,
    refresh_token_present: bool,
    session_remaining_seconds: i64,
    retry_after_remaining_seconds: Option<i64>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct RefreshTokenContext {
    refresh_token: String,
    refresh_token_expires_at: Option<i64>,
    identity_source: IdentitySource,
}

#[derive(Default)]
struct VerifierStore {
    ldap: OidcVerifier,
    keycloak: OidcVerifier,
}

/// Shared server-side session store.
///
/// Session data and per-session refresh locks are separate maps, but cleanup is coordinated so
/// expired sessions do not accumulate stale lock entries. A lock may remain temporarily while a
/// refresh operation is still holding an `Arc`; it is removed on the next cleanup pass.
#[derive(Clone, Default)]
pub(crate) struct SessionStore {
    plugin_host: Option<Arc<PluginHostInstance>>,
    event_hub: Option<BackendEventHub>,
    tokens: Arc<Mutex<HashMap<String, StoredToken>>>,
    refresh_locks: Arc<Mutex<HashMap<String, Arc<AsyncMutex<()>>>>>,
}

impl SessionStore {
    fn with_plugin_host(
        plugin_host: Arc<PluginHostInstance>,
        event_hub: BackendEventHub
    ) -> Self {
        Self {
            plugin_host: Some(plugin_host),
            event_hub: Some(event_hub),
            ..Self::default()
        }
    }

    fn notify_session_closed(&self, session_token: &str) {
        if let Some(event_hub) = &self.event_hub {
            let opaque_session_id = crate::ApiHelper::SessionContext::opaque_session_id(session_token);
            event_hub.revoke_session(&opaque_session_id);
        }
        if let Some(plugin_host) = self.plugin_host.as_deref() {
            notify_plugins_session_closed_with_host(plugin_host, session_token);
        }
    }

    fn purge_expired(&self) {
        let now = Utc::now().timestamp();
        let expired = {
            let mut tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let expired = tokens
                .iter()
                .filter(|(_, token)| token.session_expires_at <= now)
                .map(|(session_token, _)| session_token.clone())
                .collect::<Vec<_>>();
            for session_token in &expired {
                tokens.remove(session_token);
            }
            expired
        };

        for session_token in expired {
            self.notify_session_closed(&session_token);
        }

        self.cleanup_refresh_locks();
    }

    fn cleanup_refresh_locks(&self) {
        let active_tokens = {
            let tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            tokens.keys().cloned().collect::<std::collections::HashSet<_>>()
        };
        let mut locks = self.refresh_locks.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        locks.retain(|session_token, lock| {
            active_tokens.contains(session_token) || Arc::strong_count(lock) > 1
        });
    }

    fn insert_if_absent(&self, session_token: &str, token: StoredToken) -> bool {
        self.purge_expired();
        let mut tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if tokens.contains_key(session_token) {
            return false;
        }
        tokens.insert(session_token.to_owned(), token);
        true
    }

    fn replace_if_existing(&self, session_token: &str, token: StoredToken) -> bool {
        self.purge_expired();
        let mut tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !tokens.contains_key(session_token) {
            return false;
        }
        tokens.insert(session_token.to_owned(), token);
        true
    }

    fn remove(&self, session_token: &str) -> bool {
        let removed = {
            let mut tokens = self.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            tokens.remove(session_token).is_some()
        };

        if removed {
            self.notify_session_closed(session_token);
        }

        self.cleanup_refresh_locks();
        removed
    }

    fn contains(&self, session_token: &str) -> bool {
        self.purge_expired();
        self.tokens
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains_key(session_token)
    }

    fn identity_token(&self, session_token: &str) -> Option<(String, String, IdentitySource)> {
        self.purge_expired();
        self.tokens
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(session_token)
            .map(|token| {
                (token.resource.clone(), token.id_token.clone(), token.identity_source)
            })
    }

    fn access_token(&self, session_token: &str) -> Option<String> {
        self.purge_expired();
        self.tokens
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(session_token)
            .map(|token| token.keycloak_access_token.clone())
    }

    fn refresh_context(&self, session_token: &str) -> Option<RefreshTokenContext> {
        self.purge_expired();
        self.tokens
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(session_token)
            .and_then(|token| {
                token.refresh_token.as_ref().map(|refresh_token| RefreshTokenContext {
                    refresh_token: refresh_token.clone(),
                    refresh_token_expires_at: token.refresh_token_expires_at,
                    identity_source: token.identity_source,
                })
            })
    }

    fn token_ttl_snapshot(&self, session_token: &str) -> Option<TokenTtlSnapshot> {
        self.purge_expired();
        let now = Utc::now().timestamp();
        self.tokens
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(session_token)
            .map(|token| TokenTtlSnapshot {
                identity_source: token.identity_source,
                identity_token_remaining_seconds: token.identity_token_expires_at.map(|expires_at|
                    expires_at.saturating_sub(now)
                ),
                access_token_remaining_seconds: token.access_token_expires_at.map(|expires_at|
                    expires_at.saturating_sub(now)
                ),
                refresh_token_remaining_seconds: token.refresh_token_expires_at.map(|expires_at|
                    expires_at.saturating_sub(now)
                ),
                refresh_token_present: token.refresh_token.is_some(),
                session_remaining_seconds: token.session_expires_at.saturating_sub(now),
                retry_after_remaining_seconds: token.refresh_retry_after.map(|retry_after|
                    retry_after.saturating_sub(now)
                ),
            })
    }

    fn should_refresh(&self, session_token: &str, skew_seconds: i64) -> bool {
        self.purge_expired();
        let now = Utc::now().timestamp();
        self.tokens
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(session_token)
            .filter(|token| {
                token.refresh_token.is_some() &&
                    token.refresh_token_expires_at
                        .map(|expires_at| expires_at > now)
                        .unwrap_or(true) &&
                    token.refresh_retry_after.map(|retry_after| retry_after <= now).unwrap_or(true)
            })
            .and_then(|token| earliest_token_expiration(token))
            .map(|expires_at| is_within_refresh_skew(now, expires_at, skew_seconds))
            .unwrap_or(false)
    }

    fn refresh_backoff_active(&self, session_token: &str) -> bool {
        self.purge_expired();
        let now = Utc::now().timestamp();
        self.tokens
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(session_token)
            .and_then(|token| token.refresh_retry_after)
            .is_some_and(|retry_after| retry_after > now)
    }

    fn note_refresh_failure(&self, session_token: &str, backoff_seconds: i64) {
        let retry_after = Utc::now().timestamp().saturating_add(backoff_seconds.max(0));
        if
            let Some(token) = self.tokens
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .get_mut(session_token)
        {
            token.refresh_retry_after = Some(retry_after);
        }
    }

    fn refresh_lock_for_session(&self, session_token: &str) -> Arc<AsyncMutex<()>> {
        let mut locks = self.refresh_locks.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        locks
            .entry(session_token.to_owned())
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    }
}

#[cfg(all(feature = "component-test-auth", debug_assertions))]
#[derive(Debug, Clone)]
pub(crate) struct ComponentTestPrincipal {
    pub(crate) user_id: String,
    pub(crate) username: String,
    pub(crate) given_name: String,
    pub(crate) family_name: String,
    pub(crate) groups: Vec<String>,
}

#[cfg(all(feature = "component-test-auth", debug_assertions))]
#[derive(Debug, Clone)]
struct ComponentTestSession {
    principal: ComponentTestPrincipal,
    expires_at: i64,
}

#[derive(Clone)]
pub(crate) struct AuthService {
    config: Arc<MainConfig>,
    cookie_policy: CookiePolicy,
    sessions: SessionStore,
    verifiers: Arc<RwLock<VerifierStore>>,
    user_info_clients: ReusableHttpClientPool,
    reuse_user_info_client: bool,
    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    component_test_sessions: Arc<Mutex<HashMap<String, ComponentTestSession>>>,
}

impl AuthService {
    pub(crate) fn new_with_plugin_host(
        config: Arc<MainConfig>,
        cookie_policy: CookiePolicy,
        plugin_host: Arc<PluginHostInstance>,
        event_hub: BackendEventHub
    ) -> Self {
        Self::new_with_session_store(
            config,
            cookie_policy,
            SessionStore::with_plugin_host(plugin_host, event_hub)
        )
    }

    fn new_with_session_store(
        config: Arc<MainConfig>,
        cookie_policy: CookiePolicy,
        sessions: SessionStore
    ) -> Self {
        let reuse_user_info_client = env
            ::var(USERINFO_CLIENT_REUSE_ENV)
            .ok()
            .and_then(|value| super::bool_from_env(&value))
            .unwrap_or(false);
        log::info!(
            target: crate::LOGGER_TARGET,
            "API_USERINFO_CLIENT_CONFIG reuse_enabled={}",
            reuse_user_info_client
        );

        Self {
            config,
            cookie_policy,
            sessions,
            verifiers: Arc::new(RwLock::new(VerifierStore::default())),
            user_info_clients: ReusableHttpClientPool::default(),
            reuse_user_info_client,
            #[cfg(all(feature = "component-test-auth", debug_assertions))]
            component_test_sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Fetch and deserialize the OIDC UserInfo response while keeping all timing diagnostics
    /// data-minimal. Logs contain only durations, HTTP status and a categorical result; neither
    /// the access token nor response body/claims are logged.
    pub(crate) async fn fetch_user_info(
        &self,
        path: &PathBuf,
        access_token: &str,
        endpoint: &str,
        request_id: uuid::Uuid
    ) -> Result<UserInfo, String> {
        let total_started = Instant::now();
        let mut client_build_us = 0_u128;
        let mut client_acquire_us = 0_u128;
        let mut send_us = 0_u128;
        let mut body_read_us = 0_u128;
        let mut deserialize_us = 0_u128;
        let mut status: Option<u16> = None;
        let bypass_proxy =
            crate::ApiHelper::Http::SecureHttpFactory::endpoint_uses_loopback(endpoint);

        let result: Result<UserInfo, &'static str> = (async {
            let connect_timeout = crate::ApiHelper::Http::SecureHttpFactory
                ::parse_connect_timeout(None)
                .map_err(|_| "client_config_error")?;
            let request_timeout = crate::ApiHelper::Http::SecureHttpFactory
                ::parse_request_timeout(connect_timeout)
                .map_err(|_| "client_config_error")?;
            let path_string = path.to_string_lossy().into_owned();
            let allow_invalid_tls = super::oidc_allow_insecure_tls(self.config.as_ref());

            let lease = self.user_info_clients
                .acquire(
                    &path_string,
                    false,
                    "",
                    allow_invalid_tls,
                    connect_timeout,
                    request_timeout,
                    self.reuse_user_info_client,
                    bypass_proxy
                ).await
                .map_err(|_| "client_error")?;
            client_build_us = lease.client_build_us;
            client_acquire_us = lease.client_acquire_us;

            let mut authorization = HeaderValue::from_str(
                &format!("Bearer {access_token}")
            ).map_err(|_| "request_config_error")?;
            authorization.set_sensitive(true);
            let request = lease.client
                .get(endpoint)
                .header(AUTHORIZATION, authorization)
                .header(CONTENT_TYPE, "application/json");

            let send_started = Instant::now();
            let response = request.send().await.map_err(|error| {
                send_us = send_started.elapsed().as_micros();
                // Never log the request URL, headers, access token, or response body. The error
                // classification is sufficient to distinguish proxy/connectivity issues from a
                // server response while keeping authentication material out of logs.
                log::warn!(
                    target: crate::LOGGER_TARGET,
                    "API_USERINFO_SEND_ERROR request_id={} bypass_proxy={} is_connect={} is_timeout={} is_request={} is_builder={} is_redirect={}",
                    request_id,
                    bypass_proxy,
                    error.is_connect(),
                    error.is_timeout(),
                    error.is_request(),
                    error.is_builder(),
                    error.is_redirect(),
                );
                "send_error"
            })?;
            send_us = send_started.elapsed().as_micros();
            let response_status = response.status();
            status = Some(response_status.as_u16());

            let body_started = Instant::now();
            let body = response.bytes().await.map_err(|_| {
                body_read_us = body_started.elapsed().as_micros();
                "body_read_error"
            })?;
            body_read_us = body_started.elapsed().as_micros();

            if !response_status.is_success() {
                return Err("http_status_error");
            }

            let deserialize_started = Instant::now();
            let user_info = serde_json::from_slice::<UserInfo>(&body).map_err(|_| {
                deserialize_us = deserialize_started.elapsed().as_micros();
                "deserialize_error"
            })?;
            deserialize_us = deserialize_started.elapsed().as_micros();
            Ok(user_info)
        }).await;

        let result_label = match &result {
            Ok(_) => "success",
            Err(label) => *label,
        };
        if PerformanceTiming::enabled() {
            log::info!(
                target: crate::LOGGER_TARGET,
                "API_USERINFO_TIMING request_id={} client_build_us={} client_acquire_us={} send_us={} body_read_us={} deserialize_us={} total_us={} status={} result={}",
                request_id,
                client_build_us,
                client_acquire_us,
                send_us,
                body_read_us,
                deserialize_us,
                total_started.elapsed().as_micros(),
                status.map(|value| value.to_string()).unwrap_or_else(|| "none".to_owned()),
                result_label,
            );
        }

        match result {
            Ok(user_info) => Ok(user_info),
            Err("http_status_error") => Err(format!("HTTP status {}", status.unwrap_or_default())),
            Err("client_config_error") =>
                Err("Invalid UserInfo HTTP client configuration".to_owned()),
            Err("client_error") => Err("Unable to create UserInfo HTTP client".to_owned()),
            Err("request_config_error") =>
                Err("Unable to construct UserInfo HTTP request".to_owned()),
            Err("send_error") => Err("UserInfo HTTP request failed".to_owned()),
            Err("body_read_error") => Err("Unable to read UserInfo HTTP response".to_owned()),
            Err("deserialize_error") => Err("Unable to deserialize UserInfo response".to_owned()),
            Err(_) => Err("UserInfo request failed".to_owned()),
        }
    }

    pub(crate) async fn authenticate(
        &self,
        user_service: &UserService,
        path: &PathBuf,
        kc_token: &str,
        kc_id_token: Option<&String>,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String,
        request_id: uuid::Uuid
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let identity_source = IdentitySource::from_configuration(self.config.as_ref());
        if !self.load_required_verifiers(path, identity_source, request_id).await {
            return Err(
                NetworkResponse::Unauthorized(
                    "Authentication provider verification is unavailable".to_owned()
                )
            );
        }

        match identity_source {
            IdentitySource::LdapBoundary => {
                self.authenticate_with_ldap_boundary(
                    user_service,
                    path,
                    kc_token,
                    kc_refresh_token,
                    kc_access_token_expires_in,
                    kc_refresh_token_expires_in,
                    firstname,
                    lastname,
                    request_id
                ).await
            }
            IdentitySource::Keycloak => {
                self.authenticate_with_keycloak_identity(
                    user_service,
                    kc_token,
                    kc_id_token,
                    kc_refresh_token,
                    kc_access_token_expires_in,
                    kc_refresh_token_expires_in,
                    firstname,
                    lastname,
                    request_id
                ).await
            }
            IdentitySource::Auto => {
                match
                    self.authenticate_with_ldap_boundary(
                        user_service,
                        path,
                        kc_token,
                        kc_refresh_token,
                        kc_access_token_expires_in,
                        kc_refresh_token_expires_in,
                        firstname,
                        lastname,
                        request_id
                    ).await
                {
                    Ok(cookie) => Ok(cookie),
                    Err(error) => {
                        log::warn!(
                            target: crate::LOGGER_TARGET,
                            "AUTHENTICATION_PROVIDER_FALLBACK request_id={} from=ldap_boundary to=keycloak error={:?}",
                            request_id,
                            error
                        );
                        self.authenticate_with_keycloak_identity(
                            user_service,
                            kc_token,
                            kc_id_token,
                            kc_refresh_token,
                            kc_access_token_expires_in,
                            kc_refresh_token_expires_in,
                            firstname,
                            lastname,
                            request_id
                        ).await
                    }
                }
            }
        }
    }

    pub(crate) async fn refresh(
        &self,
        path: &PathBuf,
        session_token: &str,
        request_id: uuid::Uuid
    ) -> Result<(String, String), AuthError> {
        let initial_refresh_context = match self.sessions.refresh_context(session_token) {
            Some(context) => context,
            None => {
                let snapshot = self.sessions.token_ttl_snapshot(session_token);
                let reason = match snapshot.as_ref() {
                    Some(state) if !state.refresh_token_present => "refresh_token_missing",
                    Some(_) => "refresh_context_unavailable",
                    None => "session_not_found_or_expired",
                };
                log::warn!(
                    target: crate::LOGGER_TARGET,
                    "OIDC_TOKEN_REFRESH request_id={} outcome=skipped reason={} identity_source={:?} identity_token_remaining_seconds={:?} access_token_remaining_seconds={:?} refresh_token_remaining_seconds={:?} session_remaining_seconds={:?}",
                    request_id,
                    reason,
                    snapshot.as_ref().map(|state| state.identity_source),
                    snapshot.as_ref().and_then(|state| state.identity_token_remaining_seconds),
                    snapshot.as_ref().and_then(|state| state.access_token_remaining_seconds),
                    snapshot.as_ref().and_then(|state| state.refresh_token_remaining_seconds),
                    snapshot.as_ref().map(|state| state.session_remaining_seconds),
                );
                return Err(AuthError::TokenExpired);
            }
        };
        let refresh_lock = self.sessions.refresh_lock_for_session(session_token);

        let result = {
            let _refresh_guard = refresh_lock.lock().await;
            if self.sessions.refresh_backoff_active(session_token) {
                log::debug!(
                    target: crate::LOGGER_TARGET,
                    "OIDC_TOKEN_REFRESH request_id={} outcome=skipped reason=retry_backoff",
                    request_id
                );
                self.sessions
                    .identity_token(session_token)
                    .map(|(resource, token, _)| (resource, token))
                    .ok_or(AuthError::TokenExpired)
            } else {
                let snapshot = self.sessions.token_ttl_snapshot(session_token);
                let access_remaining = snapshot
                    .as_ref()
                    .and_then(|state| state.access_token_remaining_seconds);
                let identity_remaining = snapshot
                    .as_ref()
                    .and_then(|state| state.identity_token_remaining_seconds);
                let (refresh_basis, basis_remaining) = snapshot
                    .as_ref()
                    .map(|state| {
                        match
                            (
                                state.identity_token_remaining_seconds,
                                state.access_token_remaining_seconds,
                            )
                        {
                            (Some(identity), Some(access)) if identity <= access =>
                                ("identity_token", Some(identity)),
                            (Some(_), Some(access)) => ("keycloak_access_token", Some(access)),
                            (Some(identity), None) => ("identity_token", Some(identity)),
                            (None, Some(access)) => ("keycloak_access_token", Some(access)),
                            (None, None) => ("unknown", None),
                        }
                    })
                    .unwrap_or(("unknown", None));
                let reason = match basis_remaining {
                    Some(remaining) if remaining <= 0 => "token_expired",
                    Some(_) => "proactive_refresh_window",
                    None => "token_expiry_unknown",
                };
                log::info!(
                    target: crate::LOGGER_TARGET,
                    "OIDC_TOKEN_REFRESH request_id={} outcome=started reason={} refresh_basis={} identity_source={:?} identity_token_remaining_seconds={:?} access_token_remaining_seconds={:?} refresh_token_remaining_seconds={:?} refresh_token_present={} session_remaining_seconds={:?} retry_after_remaining_seconds={:?}",
                    request_id,
                    reason,
                    refresh_basis,
                    snapshot.as_ref().map(|state| state.identity_source),
                    identity_remaining,
                    access_remaining,
                    snapshot.as_ref().and_then(|state| state.refresh_token_remaining_seconds),
                    snapshot.as_ref().map(|state| state.refresh_token_present).unwrap_or(false),
                    snapshot.as_ref().map(|state| state.session_remaining_seconds),
                    snapshot.as_ref().and_then(|state| state.retry_after_remaining_seconds),
                );

                let result = self.refresh_inner(
                    path,
                    session_token,
                    &initial_refresh_context,
                    request_id
                ).await;
                if matches!(&result, Err(AuthError::RefreshAttemptFailed(_))) {
                    self.sessions.note_refresh_failure(
                        session_token,
                        REFRESH_RETRY_BACKOFF_SECONDS
                    );
                }
                match &result {
                    Ok(_) =>
                        log::info!(
                        target: crate::LOGGER_TARGET,
                        "OIDC_TOKEN_REFRESH request_id={} outcome=completed result=success",
                        request_id
                    ),
                    Err(AuthError::RefreshAttemptFailed(_)) =>
                        log::warn!(
                        target: crate::LOGGER_TARGET,
                        "OIDC_TOKEN_REFRESH request_id={} outcome=completed result=failed error_class=refresh_attempt_failed retry_backoff_seconds={}",
                        request_id,
                        REFRESH_RETRY_BACKOFF_SECONDS
                    ),
                    Err(AuthError::TokenExpired) =>
                        log::warn!(
                        target: crate::LOGGER_TARGET,
                        "OIDC_TOKEN_REFRESH request_id={} outcome=completed result=failed error_class=token_expired",
                        request_id
                    ),
                    Err(AuthError::InvalidToken) =>
                        log::warn!(
                        target: crate::LOGGER_TARGET,
                        "OIDC_TOKEN_REFRESH request_id={} outcome=completed result=failed error_class=invalid_token",
                        request_id
                    ),
                    Err(AuthError::Forbidden) =>
                        log::warn!(
                        target: crate::LOGGER_TARGET,
                        "OIDC_TOKEN_REFRESH request_id={} outcome=completed result=failed error_class=forbidden",
                        request_id
                    ),
                    Err(_) =>
                        log::warn!(
                        target: crate::LOGGER_TARGET,
                        "OIDC_TOKEN_REFRESH request_id={} outcome=completed result=failed error_class=other",
                        request_id
                    ),
                }
                result
            }
        };

        drop(refresh_lock);
        self.sessions.cleanup_refresh_locks();
        result
    }

    async fn refresh_inner(
        &self,
        path: &PathBuf,
        session_token: &str,
        initial_refresh_context: &RefreshTokenContext,
        request_id: uuid::Uuid
    ) -> Result<(String, String), AuthError> {
        let refresh_context = self.sessions
            .refresh_context(session_token)
            .ok_or(AuthError::TokenExpired)?;

        if
            refresh_context != *initial_refresh_context &&
            !self.sessions.should_refresh(session_token, refresh_skew_seconds())
        {
            return self.sessions
                .identity_token(session_token)
                .map(|(resource, token, _)| (resource, token))
                .ok_or(AuthError::TokenExpired);
        }

        if let Some(expires_at) = refresh_context.refresh_token_expires_at {
            if Utc::now().timestamp() >= expires_at {
                // An expired refresh token cannot renew the session, but it does not invalidate a
                // still-live access token. Let the request guard verify that token before refusing
                // the request; once the access token expires, normal JWT validation fails closed.
                return Err(AuthError::RefreshAttemptFailed("Refresh token has expired".to_owned()));
            }
        }

        self
            .load_keycloak_verifier(path, request_id).await
            .map_err(AuthError::RefreshAttemptFailed)?;
        if refresh_context.identity_source == IdentitySource::LdapBoundary {
            self
                .load_ldap_verifier(path, request_id).await
                .map_err(AuthError::RefreshAttemptFailed)?;
        }

        let token_response = AuthHelper::refresh_tokens(
            self.config.as_ref(),
            path,
            &refresh_context.refresh_token,
            AuthHelper::kctokenurl(self.config.as_ref()).as_str(),
            request_id
        ).await.map_err(|error|
            AuthError::RefreshAttemptFailed(format!("Token refresh failed: {error:?}"))
        )?;

        if token_response.access_token.trim().is_empty() {
            return Err(
                AuthError::RefreshAttemptFailed(
                    "Identity provider returned an empty access token during refresh".to_owned()
                )
            );
        }

        match refresh_context.identity_source {
            IdentitySource::LdapBoundary =>
                self.refresh_with_ldap_boundary(
                    path,
                    session_token,
                    &token_response,
                    &refresh_context,
                    request_id
                ).await,
            IdentitySource::Keycloak =>
                self.refresh_with_keycloak_identity(
                    session_token,
                    &token_response,
                    &refresh_context,
                    request_id
                ).await,
            IdentitySource::Auto =>
                match
                    self.refresh_with_ldap_boundary(
                        path,
                        session_token,
                        &token_response,
                        &refresh_context,
                        request_id
                    ).await
                {
                    Ok(result) => Ok(result),
                    Err(ldap_error) =>
                        self
                            .refresh_with_keycloak_identity(
                                session_token,
                                &token_response,
                                &refresh_context,
                                request_id
                            ).await
                            .map_err(|keycloak_error| {
                                if
                                    matches!(
                                        &ldap_error,
                                        AuthError::Forbidden |
                                            AuthError::InvalidToken |
                                            AuthError::TokenExpired
                                    )
                                {
                                    return ldap_error;
                                }
                                match keycloak_error {
                                    AuthError::Forbidden => AuthError::Forbidden,
                                    AuthError::InvalidToken => AuthError::InvalidToken,
                                    AuthError::TokenExpired => AuthError::TokenExpired,
                                    other =>
                                        AuthError::RefreshAttemptFailed(
                                            format!(
                                                "LDAP refresh failed: {:?}, Keycloak refresh failed: {:?}",
                                                ldap_error,
                                                other
                                            )
                                        ),
                                }
                            }),
                }
        }
    }

    pub(crate) fn should_refresh_session_tokens(&self, session_token: &str) -> bool {
        self.sessions.should_refresh(session_token, refresh_skew_seconds())
    }

    pub(crate) fn remove_token(&self, session_token: &str) -> bool {
        self.sessions.remove(session_token)
    }

    pub(crate) fn logout(&self, session_token: Option<&str>) -> bool {
        session_token
            .map(|token| {
                let regular_session_removed = self.remove_token(token);
                #[cfg(all(feature = "component-test-auth", debug_assertions))]
                let component_test_session_removed = self.remove_component_test_session(token);
                #[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
                let component_test_session_removed = false;
                regular_session_removed || component_test_session_removed
            })
            .unwrap_or(false)
    }

    /// Create a server-side synthetic principal for a Selenium/component test. The caller is
    /// responsible for authenticating the test runner before calling this method.
    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    pub(crate) fn create_component_test_session(&self, request_id: Option<uuid::Uuid>) -> String {
        self.purge_expired_component_test_sessions();

        let session_token = Uuid::new_v4().to_string();
        // Make the synthetic principal usable across configured domain plugins. Its group list is
        // derived from the server-side allowlist, never supplied by the test runner/browser.
        let mut groups = self.config.oiusergroupkeys
            .split(';')
            .skip(1)
            .map(str::trim)
            .filter(|group| !group.is_empty())
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>();
        if groups.is_empty() {
            groups.push("MV/ComponentTest".to_owned());
        }

        let session = ComponentTestSession {
            principal: ComponentTestPrincipal {
                user_id: crate::ApiHelper::component_test_identity::AUTHENTICATED_USER.to_owned(),
                username: crate::ApiHelper::component_test_identity::USERNAME.to_owned(),
                given_name: crate::ApiHelper::component_test_identity::GIVEN_NAME.to_owned(),
                family_name: crate::ApiHelper::component_test_identity::FAMILY_NAME.to_owned(),
                groups,
            },
            expires_at: Utc::now().timestamp() + super::COMPONENT_TEST_SESSION_TTL_SECONDS,
        };

        self.component_test_sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(session_token.clone(), session);

        log::info!(
            target: crate::LOGGER_TARGET,
            "Created short-lived Selenium/component-test session request_id={:?}; no identity-provider tokens were issued or stored.",
            request_id
        );
        session_token
    }

    /// Return the server-defined principal only while its backing test session remains valid.
    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    pub(crate) fn component_test_principal(
        &self,
        session_token: &str
    ) -> Option<ComponentTestPrincipal> {
        let now = Utc::now().timestamp();
        let (principal, expired) = {
            let mut sessions = self.component_test_sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match sessions.get(session_token) {
                Some(session) if session.expires_at > now => {
                    (Some(session.principal.clone()), false)
                }
                Some(_) => {
                    sessions.remove(session_token);
                    (None, true)
                }
                None => (None, false),
            }
        };

        if expired {
            self.sessions.notify_session_closed(session_token);
        }
        principal
    }

    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    fn remove_component_test_session(&self, session_token: &str) -> bool {
        let removed = self.component_test_sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(session_token)
            .is_some();
        if removed {
            self.sessions.notify_session_closed(session_token);
        }
        removed
    }

    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    fn purge_expired_component_test_sessions(&self) {
        let now = Utc::now().timestamp();
        let expired = {
            let mut sessions = self.component_test_sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let expired = sessions
                .iter()
                .filter(|(_, session)| session.expires_at <= now)
                .map(|(session_token, _)| session_token.clone())
                .collect::<Vec<_>>();
            for session_token in &expired {
                sessions.remove(session_token);
            }
            expired
        };
        for session_token in expired {
            self.sessions.notify_session_closed(&session_token);
        }
    }

    pub(crate) fn identity_token(
        &self,
        session_token: &str
    ) -> Option<(String, String, IdentitySource)> {
        self.sessions.identity_token(session_token)
    }

    pub(crate) fn keycloak_access_token(&self, session_token: &str) -> Option<String> {
        self.sessions.access_token(session_token)
    }

    #[cfg(test)]
    pub(crate) fn install_test_session(
        &self,
        session_token: &str,
        audience: &str,
        identity_token: &str,
        keycloak_access_token: &str
    ) {
        let stored = StoredToken {
            resource: audience.to_owned(),
            id_token: identity_token.to_owned(),
            identity_source: IdentitySource::Keycloak,
            keycloak_access_token: keycloak_access_token.to_owned(),
            refresh_token: None,
            identity_token_expires_at: None,
            access_token_expires_at: Some(Utc::now().timestamp() + 3600),
            refresh_token_expires_at: None,
            refresh_retry_after: None,
            session_expires_at: Utc::now().timestamp() + 3600,
        };

        assert!(
            self.sessions.insert_if_absent(session_token, stored),
            "test session token must be unique"
        );
    }

    #[cfg(test)]
    pub(crate) fn install_test_verifier(
        &self,
        issuer: impl Into<String>,
        key_id: impl Into<String>,
        public_key: jsonwebtoken::DecodingKey
    ) {
        let verifier = super::OidcVerifier::OidcVerifier::from_test_key(issuer, key_id, public_key);
        self.verifiers.write().unwrap_or_else(|poisoned| poisoned.into_inner()).keycloak = verifier;
    }

    pub(crate) fn validate_identity_token(
        &self,
        token: &str,
        audience: &str,
        identity_source: IdentitySource
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        let verifiers = self.verifiers.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        match identity_source {
            IdentitySource::LdapBoundary => verifiers.ldap.verify(token, audience),
            IdentitySource::Keycloak => verifiers.keycloak.verify(token, audience),
            IdentitySource::Auto =>
                verifiers.ldap
                    .verify(token, audience)
                    .or_else(|_| verifiers.keycloak.verify(token, audience)),
        }
    }

    pub(crate) fn validate_keycloak_access_token(
        &self,
        token: &str,
        default_audience: &str
    ) -> Result<TokenData<HashMap<String, Value>>, ErrorKind> {
        let audience = keycloak_access_token_audience(default_audience);
        let verifiers = self.verifiers.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        verifiers.keycloak.verify(token, &audience)
    }

    pub(crate) fn extract_user_groups(
        &self,
        jwt: &TokenData<HashMap<String, Value>>,
        usergroupkeys: &str
    ) -> Vec<String> {
        extract_user_groups(jwt, usergroupkeys)
    }

    pub(crate) fn has_valid_user_group(
        &self,
        jwt: &TokenData<HashMap<String, Value>>,
        usergroupkeys: &str
    ) -> bool {
        has_valid_user_group(jwt, usergroupkeys)
    }

    pub(crate) fn create_user_first_last_name(
        &self,
        jwt: &TokenData<HashMap<String, Value>>,
        userkeys: &str
    ) -> (String, String) {
        create_user_first_last_name(jwt, userkeys)
    }

    pub(crate) fn get_user_identifier(
        &self,
        jwt: &TokenData<HashMap<String, Value>>,
        userkeys: &str
    ) -> String {
        create_identifier(jwt, userkeys)
    }

    async fn load_keycloak_verifier(
        &self,
        path: &PathBuf,
        request_id: uuid::Uuid
    ) -> Result<(), String> {
        let discovery_url = format!(
            "{}/realms/{}/.well-known/openid-configuration",
            self.config.oikeycloakbase.trim_end_matches('/'),
            self.config.oirealm
        );
        let verifier = OidcVerifier::from_discovery(
            self.config.as_ref(),
            path,
            &discovery_url,
            request_id
        ).await?;
        self.verifiers.write().unwrap_or_else(|poisoned| poisoned.into_inner()).keycloak = verifier;
        Ok(())
    }

    async fn load_ldap_verifier(
        &self,
        path: &PathBuf,
        request_id: uuid::Uuid
    ) -> Result<(), String> {
        let verifier = OidcVerifier::from_discovery(
            self.config.as_ref(),
            path,
            &self.config.oildapconfigurationendpoint,
            request_id
        ).await?;
        self.verifiers.write().unwrap_or_else(|poisoned| poisoned.into_inner()).ldap = verifier;
        Ok(())
    }

    async fn load_required_verifiers(
        &self,
        path: &PathBuf,
        identity_source: IdentitySource,
        request_id: uuid::Uuid
    ) -> bool {
        if let Err(error) = self.load_keycloak_verifier(path, request_id).await {
            log::error!(target: crate::LOGGER_TARGET, "AUTHENTICATION_VERIFIER_INIT_FAILED request_id={} provider=keycloak error={}", request_id, error);
            return false;
        }

        match identity_source {
            IdentitySource::Keycloak => true,
            IdentitySource::LdapBoundary => {
                if let Err(error) = self.load_ldap_verifier(path, request_id).await {
                    log::error!(
                        target: crate::LOGGER_TARGET,
                        "AUTHENTICATION_VERIFIER_INIT_FAILED request_id={} provider=ldap error={}",
                        request_id,
                        error
                    );
                    false
                } else {
                    true
                }
            }
            IdentitySource::Auto => {
                if let Err(error) = self.load_ldap_verifier(path, request_id).await {
                    log::warn!(
                        target: crate::LOGGER_TARGET,
                        "AUTHENTICATION_VERIFIER_FALLBACK request_id={} provider=ldap error={}",
                        request_id,
                        error
                    );
                }
                true
            }
        }
    }

    async fn authenticate_with_ldap_boundary(
        &self,
        user_service: &UserService,
        path: &PathBuf,
        kc_token: &str,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String,
        request_id: uuid::Uuid
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let ldap_token = get_oi_endpoint::<LdapToken>(
            self.config.as_ref(),
            path,
            "",
            &AUTHORIZATION_BEARER_HEADER.format(&[kc_token]),
            AuthHelper::ldaptokenurl(self.config.as_ref()).as_str(),
            "LDAP_TOKEN_EXCHANGE",
            request_id
        ).await.map_err(|error| {
            NetworkResponse::Unauthorized(format!("LDAP identity exchange failed: {error}"))
        })?;

        let jwt_result = {
            let verifiers = self.verifiers.read().unwrap_or_else(|poisoned| poisoned.into_inner());
            verifiers.ldap.verify(&ldap_token.id_token, &ldap_token.resource)
        };

        let token_data = jwt_result.map_err(|error| {
            log::error!(target: crate::LOGGER_TARGET, "AUTHENTICATION_IDENTITY_VALIDATION_FAILED request_id={} provider=ldap error={:?}", request_id, error);
            NetworkResponse::Unauthorized("LDAP identity validation failed".to_owned())
        })?;
        let identity_token_remaining_seconds = jwt_expiration_claim(&token_data.claims).map(
            |expires_at| expires_at.saturating_sub(Utc::now().timestamp())
        );
        log::info!(
            target: crate::LOGGER_TARGET,
            "OIDC_IDENTITY_TOKEN_TTL request_id={} source=login identity_source=ldap_boundary identity_token_remaining_seconds={:?} broker_access_expires_in={} broker_refresh_expires_in={} broker_refresh_token_expires_in={} broker_access_token_expiration={}",
            request_id,
            identity_token_remaining_seconds,
            ldap_token.expires_in,
            ldap_token.refresh_expires_in,
            ldap_token.refresh_token_expires_in,
            ldap_token.access_token_expiration
        );

        self.create_authenticated_session(
            user_service,
            &token_data,
            &ldap_token.resource,
            &ldap_token.id_token,
            IdentitySource::LdapBoundary,
            kc_token,
            kc_refresh_token,
            kc_access_token_expires_in,
            kc_refresh_token_expires_in,
            firstname,
            lastname,
            request_id
        ).await
    }

    async fn authenticate_with_keycloak_identity(
        &self,
        user_service: &UserService,
        kc_token: &str,
        kc_id_token: Option<&String>,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String,
        request_id: uuid::Uuid
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let identity_token = kc_id_token
            .map(String::as_str)
            .filter(|token| !token.trim().is_empty())
            .unwrap_or(kc_token);
        let has_id_token = kc_id_token.is_some_and(|token| !token.trim().is_empty());
        let identity_audience = if has_id_token {
            keycloak_identity_token_audience(&self.config.oiclientid)
        } else {
            keycloak_access_token_audience(&self.config.oiclientid)
        };
        let jwt_result = {
            let verifiers = self.verifiers.read().unwrap_or_else(|poisoned| poisoned.into_inner());
            if has_id_token {
                let audience = keycloak_identity_token_audience(&self.config.oiclientid);
                verifiers.keycloak.verify(identity_token, &audience)
            } else {
                verifiers.keycloak.verify(identity_token, &identity_audience)
            }
        };

        let token_data = jwt_result.map_err(|error| {
            log::error!(target: crate::LOGGER_TARGET, "AUTHENTICATION_IDENTITY_VALIDATION_FAILED request_id={} provider=keycloak error={:?}", request_id, error);
            NetworkResponse::Unauthorized("Keycloak identity validation failed".to_owned())
        })?;

        self.create_authenticated_session(
            user_service,
            &token_data,
            &identity_audience,
            identity_token,
            IdentitySource::Keycloak,
            kc_token,
            kc_refresh_token,
            kc_access_token_expires_in,
            kc_refresh_token_expires_in,
            firstname,
            lastname,
            request_id
        ).await
    }

    async fn create_authenticated_session(
        &self,
        user_service: &UserService,
        user_token_data: &TokenData<HashMap<String, Value>>,
        resource: &str,
        identity_token: &str,
        identity_source: IdentitySource,
        kc_token: &str,
        kc_refresh_token: Option<&String>,
        kc_access_token_expires_in: Option<u64>,
        kc_refresh_token_expires_in: Option<u64>,
        firstname: &mut String,
        lastname: &mut String,
        request_id: uuid::Uuid
    ) -> Result<Cookie<'static>, NetworkResponse> {
        let keycloak_token_data = (
            {
                let verifiers = self.verifiers
                    .read()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                keycloak_access_token_data_from(
                    &verifiers.keycloak,
                    kc_token,
                    &self.config.oiclientid
                )
            }
        ).ok_or_else(|| {
            NetworkResponse::Unauthorized("Keycloak access token validation failed".to_owned())
        })?;

        if !has_valid_user_group(&keycloak_token_data, &self.config.oiusergroupkeys) {
            return Err(NetworkResponse::Forbidden("No valid user group found".to_owned()));
        }

        let session_token = create_session_id().map_err(|error| {
            log::error!(target: crate::LOGGER_TARGET, "AUTHENTICATION_SESSION_CREATE_FAILED request_id={} error={}", request_id, error);
            NetworkResponse::InternalServerError(
                "Unable to create authentication session".to_owned()
            )
        })?;

        let user_json = create_user_object(user_token_data, &self.config.oiuserkeys).map_err(
            |error| {
                let response = NetworkResponse::ServiceUnavailable {
                    message: "Unable to create user information".to_owned(),
                    detailed_message: Some(error),
                };
                response
            }
        )?;

        let user_identifier = create_identifier(user_token_data, &self.config.oiuserkeys);
        let (given_name, family_name) = create_user_first_last_name(
            user_token_data,
            &self.config.oiuserkeys
        );
        *firstname = given_name;
        *lastname = family_name;

        let user = serde_json::from_str::<UserCore>(&user_json).map_err(|error| {
            log::error!(target: crate::LOGGER_TARGET, "AUTHENTICATION_USER_PAYLOAD_INVALID request_id={} error={}", request_id, error);
            NetworkResponse::InternalServerError(
                "Authenticated user could not be persisted".to_owned()
            )
        })?;

        let authenticated_user = user_identifier.clone();
        let system_user = self.config.systemuser.clone();
        let user_service_clone = user_service.clone();
        rocket::tokio::task
            ::spawn_blocking(move || {
                user_service_clone.persist_user(&authenticated_user, false, &system_user, user)
            }).await
            .map_err(|error| {
                log::error!(target: crate::LOGGER_TARGET, "AUTHENTICATION_USER_PERSIST_TASK_FAILED request_id={} error={}", request_id, error);
                let response = NetworkResponse::ServiceUnavailable {
                    message: "Unable to crate user identity task".to_owned(),
                    detailed_message: Some(error.to_string()),
                };
                response
            })?
            .map_err(|error| {
                log::error!(target: crate::LOGGER_TARGET, "AUTHENTICATION_USER_PERSIST_FAILED request_id={} error={}", request_id, error);
                let response = NetworkResponse::ServiceUnavailable {
                    message: "Unable to persist user information".to_owned(),
                    detailed_message: Some(error.to_string()),
                };
                response
            })?;

        let now = Utc::now().timestamp();
        let identity_token_expires_at = jwt_expiration_claim(&user_token_data.claims);
        let identity_token_remaining_seconds = identity_token_expires_at.map(|expires_at|
            expires_at.saturating_sub(now)
        );
        let keycloak_access_token_expires_at = jwt_expiration_claim(
            &keycloak_token_data.claims
        ).or_else(|| expires_at_from_now(kc_access_token_expires_in));
        let keycloak_access_token_remaining_seconds = keycloak_access_token_expires_at.map(
            |expires_at| expires_at.saturating_sub(now)
        );
        log::info!(
            target: crate::LOGGER_TARGET,
            "OIDC_TOKEN_TTL request_id={} source=login identity_source={:?} identity_token_remaining_seconds={:?} keycloak_access_token_remaining_seconds={:?} keycloak_access_token_expires_in_response={:?} keycloak_refresh_token_expires_in_response={:?} configured_session_seconds={}",
            request_id,
            identity_source,
            identity_token_remaining_seconds,
            keycloak_access_token_remaining_seconds,
            kc_access_token_expires_in,
            kc_refresh_token_expires_in,
            self.config.cookieExpireSeconds
        );

        let stored_token = StoredToken {
            resource: resource.to_owned(),
            id_token: identity_token.to_owned(),
            identity_source,
            keycloak_access_token: kc_token.to_owned(),
            refresh_token: kc_refresh_token.cloned(),
            identity_token_expires_at,
            access_token_expires_at: keycloak_access_token_expires_at,
            refresh_token_expires_at: expires_at_from_now(kc_refresh_token_expires_in),
            refresh_retry_after: None,
            session_expires_at: Utc::now().timestamp() + self.config.cookieExpireSeconds,
        };

        if !self.sessions.insert_if_absent(&session_token, stored_token) {
            return Err(
                NetworkResponse::InternalServerError(
                    "Unable to create authentication session".to_owned()
                )
            );
        }

        log::info!(target: crate::LOGGER_TARGET, "AUTHENTICATION_SESSION_ESTABLISHED request_id={} user={}", request_id, user_identifier);
        Ok(self.cookie_policy.session_cookie(&session_token))
    }

    async fn refresh_with_ldap_boundary(
        &self,
        path: &PathBuf,
        session_token: &str,
        token_response: &TokenResponse,
        refresh_context: &RefreshTokenContext,
        request_id: uuid::Uuid
    ) -> Result<(String, String), AuthError> {
        let ldap_token = get_oi_endpoint::<LdapToken>(
            self.config.as_ref(),
            path,
            "",
            &AUTHORIZATION_BEARER_HEADER.format(&[&token_response.access_token]),
            AuthHelper::ldaptokenurl(self.config.as_ref()).as_str(),
            "LDAP_TOKEN_REFRESH",
            request_id
        ).await.map_err(|error|
            AuthError::RefreshAttemptFailed(format!("LDAP identity refresh failed: {error}"))
        )?;

        let jwt_result = {
            let verifiers = self.verifiers.read().unwrap_or_else(|poisoned| poisoned.into_inner());
            verifiers.ldap.verify(&ldap_token.id_token, &ldap_token.resource)
        };

        let identity_token_data = jwt_result.map_err(|error| {
            log::warn!(
                target: crate::LOGGER_TARGET,
                "OIDC_TOKEN_VALIDATION request_id={} component=refreshed_identity_token identity_source=ldap_boundary result=failed error={:?}",
                request_id,
                error
            );
            self.remove_token(session_token);
            AuthError::OtherError(format!("LDAP identity token validation failed: {:?}", error))
        })?;
        let identity_token_expires_at = jwt_expiration_claim(&identity_token_data.claims);
        log::info!(
            target: crate::LOGGER_TARGET,
            "OIDC_IDENTITY_TOKEN_TTL request_id={} source=refresh identity_source=ldap_boundary identity_token_remaining_seconds={:?} broker_access_expires_in={} broker_refresh_expires_in={} broker_refresh_token_expires_in={} broker_access_token_expiration={}",
            request_id,
            identity_token_expires_at.map(|expires_at| expires_at.saturating_sub(Utc::now().timestamp())),
            ldap_token.expires_in,
            ldap_token.refresh_expires_in,
            ldap_token.refresh_token_expires_in,
            ldap_token.access_token_expiration
        );

        let keycloak_access_token_expires_at = self.validate_refreshed_keycloak_access_token(
            &token_response.access_token
        )?;

        self.persist_refreshed_token(
            session_token,
            ldap_token.resource,
            ldap_token.id_token,
            IdentitySource::LdapBoundary,
            identity_token_expires_at,
            keycloak_access_token_expires_at,
            token_response,
            refresh_context,
            request_id
        )
    }

    async fn refresh_with_keycloak_identity(
        &self,
        session_token: &str,
        token_response: &TokenResponse,
        refresh_context: &RefreshTokenContext,
        request_id: uuid::Uuid
    ) -> Result<(String, String), AuthError> {
        let has_id_token = token_response.id_token
            .as_ref()
            .is_some_and(|token| !token.trim().is_empty());
        let identity_token = token_response.id_token
            .as_deref()
            .filter(|token| !token.trim().is_empty())
            .unwrap_or(token_response.access_token.as_str());
        let identity_audience = if has_id_token {
            keycloak_identity_token_audience(&self.config.oiclientid)
        } else {
            keycloak_access_token_audience(&self.config.oiclientid)
        };

        let jwt_result = {
            let verifiers = self.verifiers.read().unwrap_or_else(|poisoned| poisoned.into_inner());
            verifiers.keycloak.verify(identity_token, &identity_audience)
        };

        let identity_token_data = jwt_result.map_err(|error| {
            log::warn!(
                target: crate::LOGGER_TARGET,
                "OIDC_TOKEN_VALIDATION request_id={} component=refreshed_identity_token identity_source=keycloak result=failed error={:?}",
                request_id,
                error
            );
            self.remove_token(session_token);
            AuthError::OtherError(format!("Keycloak identity token validation failed: {:?}", error))
        })?;
        let identity_token_expires_at = jwt_expiration_claim(&identity_token_data.claims);

        let keycloak_access_token_expires_at = self.validate_refreshed_keycloak_access_token(
            &token_response.access_token
        )?;

        self.persist_refreshed_token(
            session_token,
            identity_audience,
            identity_token.to_owned(),
            IdentitySource::Keycloak,
            identity_token_expires_at,
            keycloak_access_token_expires_at,
            token_response,
            refresh_context,
            request_id
        )
    }

    fn validate_refreshed_keycloak_access_token(
        &self,
        access_token: &str
    ) -> Result<i64, AuthError> {
        let verifiers = self.verifiers.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        let token_data = keycloak_access_token_data_from(
            &verifiers.keycloak,
            access_token,
            &self.config.oiclientid
        ).ok_or(AuthError::InvalidToken)?;
        let expires_at = jwt_expiration_claim(&token_data.claims).ok_or(AuthError::InvalidToken)?;

        if has_valid_user_group(&token_data, &self.config.oiusergroupkeys) {
            Ok(expires_at)
        } else {
            Err(AuthError::Forbidden)
        }
    }

    fn persist_refreshed_token(
        &self,
        session_token: &str,
        resource: String,
        identity_token: String,
        identity_source: IdentitySource,
        identity_token_expires_at: Option<i64>,
        keycloak_access_token_expires_at: i64,
        token_response: &TokenResponse,
        refresh_context: &RefreshTokenContext,
        request_id: uuid::Uuid
    ) -> Result<(String, String), AuthError> {
        if !self.sessions.contains(session_token) {
            return Err(AuthError::TokenExpired);
        }

        let refresh_token = token_response.refresh_token
            .clone()
            .or_else(|| Some(refresh_context.refresh_token.clone()));
        let refresh_token_expires_at = token_response.refresh_expires_in
            .and_then(|expires_in| expires_at_from_now(Some(expires_in)))
            .or(refresh_context.refresh_token_expires_at);

        let now = Utc::now().timestamp();
        let identity_token_remaining_seconds = identity_token_expires_at.map(|expires_at|
            expires_at.saturating_sub(now)
        );
        let keycloak_access_token_remaining_seconds =
            keycloak_access_token_expires_at.saturating_sub(now);
        log::info!(
            target: crate::LOGGER_TARGET,
            "OIDC_TOKEN_TTL request_id={} source=refresh identity_source={:?} identity_token_remaining_seconds={:?} keycloak_access_token_remaining_seconds={} keycloak_access_token_expires_in_response={} keycloak_refresh_token_expires_in_response={:?} configured_session_seconds={}",
            request_id,
            identity_source,
            identity_token_remaining_seconds,
            keycloak_access_token_remaining_seconds,
            token_response.expires_in,
            token_response.refresh_expires_in,
            self.config.cookieExpireSeconds
        );

        let stored_token = StoredToken {
            resource,
            id_token: identity_token,
            identity_source,
            keycloak_access_token: token_response.access_token.clone(),
            refresh_token,
            identity_token_expires_at,
            access_token_expires_at: Some(keycloak_access_token_expires_at),
            refresh_token_expires_at,
            refresh_retry_after: None,
            session_expires_at: Utc::now().timestamp() + self.config.cookieExpireSeconds,
        };

        if !self.sessions.replace_if_existing(session_token, stored_token) {
            return Err(AuthError::TokenExpired);
        }

        self.sessions
            .identity_token(session_token)
            .map(|(resource, token, _)| (resource, token))
            .ok_or(AuthError::TokenExpired)
    }

    #[allow(dead_code)]
    pub(crate) fn cookie_policy(&self) -> &CookiePolicy {
        &self.cookie_policy
    }
}

fn env_value_or_default(names: &[&str], default_value: &str) -> String {
    names
        .iter()
        .find_map(|name| env::var(name).ok())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default_value.to_owned())
}

fn keycloak_identity_token_audience(default_audience: &str) -> String {
    env_value_or_default(
        &["OIDC_ID_TOKEN_AUDIENCE", "KEYCLOAK_ID_TOKEN_AUDIENCE", "AUTH_ID_TOKEN_AUDIENCE"],
        default_audience
    )
}

fn keycloak_access_token_audience(default_audience: &str) -> String {
    env_value_or_default(
        &[
            "OIDC_ACCESS_TOKEN_AUDIENCE",
            "KEYCLOAK_ACCESS_TOKEN_AUDIENCE",
            "AUTH_ACCESS_TOKEN_AUDIENCE",
        ],
        default_audience
    )
}

fn claim_as_string(jwt: &TokenData<HashMap<String, Value>>, key: &str) -> String {
    jwt.claims
        .get(key)
        .and_then(|value| value.as_str().map(ToOwned::to_owned))
        .unwrap_or_default()
}

fn claim_as_string_with_default(
    jwt: &TokenData<HashMap<String, Value>>,
    keys: &[&str],
    index: usize,
    default_key: &str
) -> String {
    let key = keys.get(index).copied().unwrap_or(default_key).trim();
    let key = if key.is_empty() { default_key } else { key };
    claim_as_string(jwt, key)
}

fn create_session_id() -> Result<String, rand::rand_core::OsError> {
    let mut bytes = [0u8; 32];
    let mut random = rand::rngs::OsRng;
    random.try_fill_bytes(&mut bytes)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

fn is_within_refresh_skew(now: i64, expires_at: i64, skew_seconds: i64) -> bool {
    now.saturating_add(skew_seconds.max(0)) >= expires_at
}

fn earliest_token_expiration(token: &StoredToken) -> Option<i64> {
    match (token.identity_token_expires_at, token.access_token_expires_at) {
        (Some(identity), Some(access)) => Some(identity.min(access)),
        (Some(identity), None) => Some(identity),
        (None, Some(access)) => Some(access),
        (None, None) => None,
    }
}

fn jwt_expiration_claim(claims: &HashMap<String, Value>) -> Option<i64> {
    claims
        .get("exp")
        .and_then(|value| {
            value
                .as_i64()
                .or_else(|| value.as_u64().and_then(|seconds| i64::try_from(seconds).ok()))
        })
}

fn expires_at_from_now(expires_in_seconds: Option<u64>) -> Option<i64> {
    expires_in_seconds.map(|seconds| Utc::now().timestamp() + (seconds as i64))
}

fn configured_group_claim(usergroupkeys: &str) -> &str {
    let claim = usergroupkeys.split(';').next().unwrap_or("groups").trim();
    if claim.is_empty() {
        "groups"
    } else {
        claim
    }
}

fn string_values_from_claim(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) =>
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(ToOwned::to_owned)
                .collect(),
        Value::String(item) =>
            item
                .split(&[',', ';'][..])
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(ToOwned::to_owned)
                .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn normalize_group_name(group: &str) -> String {
    group.trim().trim_start_matches('/').to_ascii_lowercase()
}

fn extract_user_groups(
    jwt: &TokenData<HashMap<String, Value>>,
    usergroupkeys: &str
) -> Vec<String> {
    let claim = configured_group_claim(usergroupkeys);
    jwt.claims.get(claim).map(string_values_from_claim).unwrap_or_default()
}

fn has_valid_user_group(jwt: &TokenData<HashMap<String, Value>>, usergroupkeys: &str) -> bool {
    let allowed_groups = usergroupkeys
        .split(';')
        .skip(1)
        .map(normalize_group_name)
        .filter(|group| !group.is_empty())
        .collect::<Vec<_>>();
    if allowed_groups.is_empty() {
        return false;
    }

    extract_user_groups(jwt, usergroupkeys)
        .iter()
        .map(|group| normalize_group_name(group))
        .any(|group| allowed_groups.iter().any(|allowed| allowed == &group))
}

fn create_user_object(
    jwt: &TokenData<HashMap<String, Value>>,
    userkeys: &str
) -> Result<String, String> {
    let params = userkeys.split(';').collect::<Vec<_>>();
    let user = UserCore {
        id: Uuid::new_v4().to_string(),
        user_id: claim_as_string_with_default(jwt, &params, 0, "sub"),
        user_name: {
            let configured = claim_as_string_with_default(jwt, &params, 1, "unique_name");
            if configured.is_empty() {
                claim_as_string_with_default(jwt, &params, 2, "preferred_username")
            } else {
                configured
            }
        },
        first_name: claim_as_string_with_default(jwt, &params, 3, "given_name"),
        last_name: claim_as_string_with_default(jwt, &params, 4, "family_name"),
        api_key: None,
    };

    serde_json::to_string(&user).map_err(|error| error.to_string())
}

fn create_identifier(jwt: &TokenData<HashMap<String, Value>>, userkeys: &str) -> String {
    let params = userkeys.split(';').collect::<Vec<_>>();
    let user_id = claim_as_string_with_default(jwt, &params, 0, "sub");
    let configured = claim_as_string_with_default(jwt, &params, 1, "unique_name");
    let user_name = if configured.is_empty() {
        claim_as_string_with_default(jwt, &params, 2, "preferred_username")
    } else {
        configured
    };
    format!("{},{}", user_name, user_id)
}

fn create_user_first_last_name(
    jwt: &TokenData<HashMap<String, Value>>,
    userkeys: &str
) -> (String, String) {
    let params = userkeys.split(';').collect::<Vec<_>>();
    (
        claim_as_string_with_default(jwt, &params, 3, "given_name"),
        claim_as_string_with_default(jwt, &params, 4, "family_name"),
    )
}

fn keycloak_access_token_data_from(
    verifier: &OidcVerifier,
    token: &str,
    default_audience: &str
) -> Option<TokenData<HashMap<String, Value>>> {
    verifier.verify(token, &keycloak_access_token_audience(default_audience)).ok()
}

#[cfg(test)]
mod session_store_tests {
    use super::*;

    fn stored_token() -> StoredToken {
        StoredToken {
            resource: "audience".to_owned(),
            id_token: "id-token".to_owned(),
            identity_source: IdentitySource::Keycloak,
            keycloak_access_token: "access-token".to_owned(),
            refresh_token: Some("refresh-token".to_owned()),
            identity_token_expires_at: Some(Utc::now().timestamp() + 3600),
            access_token_expires_at: Some(Utc::now().timestamp() + 3600),
            refresh_token_expires_at: Some(Utc::now().timestamp() + 7200),
            refresh_retry_after: None,
            session_expires_at: Utc::now().timestamp() + 7200,
        }
    }

    #[test]
    fn token_ttl_snapshot_reports_remaining_lifetimes_without_exposing_token_values() {
        let store = SessionStore::default();
        let now = Utc::now().timestamp();
        let mut token = stored_token();
        token.identity_token_expires_at = Some(now + 1_800);
        token.access_token_expires_at = Some(now + 3_600);
        token.refresh_token_expires_at = Some(now + 7_200);
        token.session_expires_at = now + 28_800;
        assert!(store.insert_if_absent("session", token));

        let snapshot = store.token_ttl_snapshot("session").expect("session should exist");
        let identity_remaining = snapshot.identity_token_remaining_seconds.expect(
            "identity TTL should exist"
        );
        let access_remaining =
            snapshot.access_token_remaining_seconds.expect("access TTL should exist");
        let refresh_remaining = snapshot.refresh_token_remaining_seconds.expect(
            "refresh TTL should exist"
        );
        assert!((1_799..=1_800).contains(&identity_remaining));
        assert!((3_599..=3_600).contains(&access_remaining));
        assert!((7_199..=7_200).contains(&refresh_remaining));
        assert!(snapshot.refresh_token_present);
        assert!((28_799..=28_800).contains(&snapshot.session_remaining_seconds));
        assert_eq!(snapshot.retry_after_remaining_seconds, None);
    }

    #[test]
    fn jwt_expiration_claim_reads_numeric_exp_without_token_content() {
        let claims = HashMap::from([("exp".to_owned(), Value::from(1_800_000_000_i64))]);
        assert_eq!(jwt_expiration_claim(&claims), Some(1_800_000_000));
        let no_exp = HashMap::from([("sub".to_owned(), Value::from("user"))]);
        assert_eq!(jwt_expiration_claim(&no_exp), None);
    }

    #[test]
    fn refresh_skew_starts_before_expiration_and_does_not_define_token_lifetime() {
        let now = 1_000_i64;

        assert!(!is_within_refresh_skew(now, now + 3_600, 60));
        assert!(!is_within_refresh_skew(now, now + 61, 60));
        assert!(is_within_refresh_skew(now, now + 60, 60));
        assert!(is_within_refresh_skew(now, now + 1, 60));
        assert!(is_within_refresh_skew(now, now - 1, 60));
    }

    #[test]
    fn negative_refresh_skew_is_treated_as_zero() {
        assert!(!is_within_refresh_skew(1_000, 1_001, -60));
        assert!(is_within_refresh_skew(1_000, 1_000, -60));
    }

    #[test]
    fn earlier_identity_token_expiry_triggers_refresh_before_keycloak_access_token_expiry() {
        let store = SessionStore::default();
        let now = Utc::now().timestamp();
        let mut token = stored_token();
        token.identity_token_expires_at = Some(now + 80);
        token.access_token_expires_at = Some(now + 3_600);
        token.refresh_token_expires_at = Some(now + 7_200);
        assert!(store.insert_if_absent("session", token));

        // An 80-second identity token should trigger proactive refresh once it enters the 60-second window.
        assert!(!store.should_refresh("session", 60));
        {
            let mut tokens = store.tokens.lock().unwrap();
            tokens.get_mut("session").expect("session exists").identity_token_expires_at = Some(
                now + 59
            );
        }
        assert!(store.should_refresh("session", 60));
    }

    #[test]
    fn expired_refresh_token_does_not_trigger_an_early_refresh_of_a_live_access_token() {
        let store = SessionStore::default();
        let now = Utc::now().timestamp();
        let mut token = stored_token();
        token.access_token_expires_at = Some(now + 3_600);
        token.refresh_token_expires_at = Some(now - 1);
        assert!(store.insert_if_absent("session", token));

        assert!(!store.should_refresh("session", 60));
    }

    #[test]
    fn failed_refresh_backoff_suppresses_retries_until_the_retry_time() {
        let store = SessionStore::default();
        let now = Utc::now().timestamp();
        let mut token = stored_token();
        token.access_token_expires_at = Some(now + 30);
        token.refresh_token_expires_at = Some(now + 7_200);
        assert!(store.insert_if_absent("session", token));

        store.note_refresh_failure("session", 5);
        assert!(store.refresh_backoff_active("session"));
        assert!(!store.should_refresh("session", 60));

        {
            let mut tokens = store.tokens.lock().unwrap();
            tokens.get_mut("session").expect("session exists").refresh_retry_after = Some(now - 1);
        }
        assert!(!store.refresh_backoff_active("session"));
        assert!(store.should_refresh("session", 60));
    }

    #[test]
    fn live_refresh_token_triggers_refresh_only_inside_the_skew_window() {
        let store = SessionStore::default();
        let now = Utc::now().timestamp();
        let mut token = stored_token();
        token.access_token_expires_at = Some(now + 3_600);
        token.refresh_token_expires_at = Some(now + 7_200);
        assert!(store.insert_if_absent("session", token));
        assert!(!store.should_refresh("session", 60));

        {
            let mut tokens = store.tokens.lock().unwrap();
            tokens.get_mut("session").expect("session exists").access_token_expires_at = Some(
                now + 60
            );
        }
        assert!(store.should_refresh("session", 60));
    }

    #[test]
    fn refresh_lock_is_cleaned_after_session_removal() {
        let store = SessionStore::default();
        assert!(store.insert_if_absent("session", stored_token()));

        let lock = store.refresh_lock_for_session("session");
        assert!(store.refresh_locks.lock().unwrap().contains_key("session"));

        assert!(store.remove("session"));
        drop(lock);
        store.cleanup_refresh_locks();

        assert!(!store.refresh_locks.lock().unwrap().contains_key("session"));
    }

    #[test]
    fn refresh_cannot_recreate_a_removed_session() {
        let store = SessionStore::default();
        assert!(store.insert_if_absent("session", stored_token()));
        assert!(store.remove("session"));

        assert!(!store.replace_if_existing("session", stored_token()));
        assert!(!store.contains("session"));
    }

    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    #[test]
    fn component_test_session_uses_server_side_identity_and_logout_revokes_it() {
        let config = Arc::new(MainConfig::default());
        let cookie_policy = CookiePolicy::from_config(config.as_ref());
        let auth = AuthService::new(config, cookie_policy);
        let session_token = auth.create_component_test_session(None);

        let principal = auth
            .component_test_principal(&session_token)
            .expect("new component-test session should have a server-side principal");
        assert_eq!(principal.username, "component-test");
        assert_eq!(principal.user_id, "component-test,component-test");
        assert_eq!(principal.groups, vec!["MV/ComponentTest".to_owned()]);

        assert!(auth.logout(Some(&session_token)));
        assert!(auth.component_test_principal(&session_token).is_none());
    }

    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    #[test]
    fn expired_component_test_session_is_rejected() {
        let config = Arc::new(MainConfig::default());
        let cookie_policy = CookiePolicy::from_config(config.as_ref());
        let auth = AuthService::new(config, cookie_policy);
        let session_token = auth.create_component_test_session(None);
        {
            let mut sessions = auth.component_test_sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            sessions.get_mut(&session_token).expect("session exists").expires_at = 0;
        }

        assert!(auth.component_test_principal(&session_token).is_none());
    }
}
