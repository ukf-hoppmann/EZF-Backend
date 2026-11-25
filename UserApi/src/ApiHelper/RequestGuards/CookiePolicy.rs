//! Centralized cookie policy used by login, session renewal, and logout.

use ApplicationConfig::MainConfig;
use rocket::http::{ Cookie, SameSite };
use rocket::time::{ Duration, OffsetDateTime };

use super::SID_TOKEN;

const OIDC_STATE_COOKIE: &str = "OIDC_STATE";
#[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
const OIDC_STATE_MAX_AGE_SECONDS: i64 = 600;

#[derive(Clone, Debug)]
pub(crate) struct CookiePolicy {
    domain: Option<String>,
    secure: bool,
    http_only: bool,
    session_lifetime_seconds: i64,
}

impl CookiePolicy {
    pub(crate) fn from_config(config: &MainConfig) -> Self {
        Self {
            domain: normalized_cookie_domain(config.domain.as_deref()),
            secure: config.secureCookie,
            http_only: config.httpOnlyCookie,
            session_lifetime_seconds: config.cookieExpireSeconds.max(0),
        }
    }

    pub(crate) fn session_cookie(&self, session_token: &str) -> Cookie<'static> {
        self.build_cookie(SID_TOKEN, session_token, self.session_lifetime_seconds, self.http_only)
    }

    /// Cookie for the short-lived synthetic session used by Selenium/component tests.
    /// This method and its fixed lifetime are compiled only into an explicit debug test build.
    #[cfg(all(feature = "component-test-auth", debug_assertions))]
    pub(crate) fn component_test_session_cookie(&self, session_token: &str) -> Cookie<'static> {
        self.build_cookie(SID_TOKEN, session_token, super::COMPONENT_TEST_SESSION_TTL_SECONDS, true)
    }

    pub(crate) fn removal_cookie(&self) -> Cookie<'static> {
        let mut cookie = self.build_cookie(SID_TOKEN, "", 0, self.http_only);
        cookie.set_expires(Some(OffsetDateTime::UNIX_EPOCH));
        cookie
    }

    #[cfg(not(all(feature = "component-test-auth", debug_assertions)))]
    pub(crate) fn oidc_state_cookie(&self, state: &str) -> Cookie<'static> {
        self.build_cookie(OIDC_STATE_COOKIE, state, OIDC_STATE_MAX_AGE_SECONDS, true)
    }

    pub(crate) fn oidc_state_removal_cookie(&self) -> Cookie<'static> {
        let mut cookie = self.build_cookie(OIDC_STATE_COOKIE, "", 0, true);
        cookie.set_expires(Some(OffsetDateTime::UNIX_EPOCH));
        cookie
    }

    fn build_cookie(
        &self,
        name: &str,
        value: &str,
        lifetime_seconds: i64,
        http_only: bool
    ) -> Cookie<'static> {
        let mut builder = Cookie::build(Cookie::new(name.to_owned(), value.to_owned()))
            .path("/")
            .same_site(SameSite::Lax)
            .secure(self.secure)
            .http_only(http_only);

        if lifetime_seconds > 0 {
            let expires = OffsetDateTime::now_utc() + Duration::seconds(lifetime_seconds);
            builder = builder.expires(expires);
        }

        if let Some(domain) = self.domain.as_deref() {
            builder = builder.domain(domain.to_owned());
        }

        builder.build()
    }
}

fn normalized_cookie_domain(domain: Option<&str>) -> Option<String> {
    domain
        .map(str::trim)
        .filter(|domain| !domain.is_empty() && !domain.eq_ignore_ascii_case("localhost"))
        .map(ToOwned::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localhost_does_not_get_an_explicit_cookie_domain() {
        let config = MainConfig {
            domain: Some("localhost".to_owned()),
            ..Default::default()
        };
        let policy = CookiePolicy::from_config(&config);
        assert!(policy.domain.is_none());
    }

    #[test]
    fn production_domain_is_used_consistently() {
        let config = MainConfig {
            domain: Some("backend.example.org".to_owned()),
            secureCookie: true,
            httpOnlyCookie: true,
            cookieExpireSeconds: 3600,
            ..Default::default()
        };
        let policy = CookiePolicy::from_config(&config);
        let cookie = policy.session_cookie("session");
        assert_eq!(cookie.domain(), Some("backend.example.org"));
        assert!(cookie.secure().unwrap_or_default());
        assert!(cookie.http_only().unwrap_or_default());
        assert_eq!(cookie.same_site(), Some(SameSite::Lax));
    }
}
