# Selenium/component-test authentication

The `component-test-auth` Cargo feature provides a debug-build-only synthetic login for automated
Selenium UI tests. With the feature enabled, the existing browser entry point `GET /login` creates
a short-lived server-side test session and redirects back to the configured frontend. No frontend
code changes, special POST request, custom header, or test API key are required. When this feature is
absent, the normal `GET /login` continues to perform the OIDC/Keycloak redirect.

## Start the test build

From the workspace root, enable the feature and explicitly opt into automatic test login:

```sh
export EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN=1
cargo run -p BackendSrv --features component-test-auth
```

The runtime variable is a second opt-in in addition to the Cargo feature. Without it, the test-mode
`GET /login` returns `403` and does not set a cookie. The feature code is also compiled only when
Rust `debug_assertions` are enabled, so it is absent from release builds.

By default, the endpoint requires both a loopback client connection and a `localhost`/`.localhost`
Host name. For a Selenium runner in a dedicated container/network, the operator may explicitly set
`EZF_COMPONENT_TEST_AUTH_ALLOW_NON_LOOPBACK=1`; do this only when the backend is reachable solely
from a dedicated, isolated test network. This override does not remove the runtime opt-in requirement.
Do not use this feature on a production or otherwise untrusted/shared instance: while enabled, any
client that can reach the permitted test endpoint can obtain the synthetic test identity.

## Browser flow

1. Start the backend with `component-test-auth` and `EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN=1`.
2. Open the existing frontend and use its normal Login action. The UI's existing `GET /login`
   navigation hits the feature-specific route; no separate Selenium bootstrap endpoint is involved.
3. The backend creates a random server-side session for the predefined `component-test` identity,
   responds with `Set-Cookie: sid_token=...`, and redirects to the configured frontend URL. The
   response does not include JSON, access tokens, or refresh tokens. The cookie is HttpOnly, uses the
   configured Secure setting, SameSite=Lax, and a 30-minute lifetime.
4. The frontend's normal `/isAuthenticated` check, `/pluginCatalog` call, and all mounted plugin
   endpoints use the regular route handlers and shared authentication guards. Only the server-issued
   component-test session bypasses OIDC/UserInfo/Keycloak UMA checks. For test sessions,
   `/getLogoutUrl` points back to the configured frontend rather than the real identity provider.

## Scope and limitations

- The synthetic user is `component-test` (display name `Selenium Component Test`) with the fixed
  `user_id` `component-test,component-test`. Its group list is derived from the configured allowed
  groups in `oiusergroupkeys`, and falls back to `MV/ComponentTest` if none are configured. This is
  intentionally a full-access test principal, not a least-privilege production identity.
- Test sessions expire after 30 minutes and are removed on logout/expiry.
- This mode does not test redirects to the real provider, OIDC code exchange, LDAP behavior, token
  refresh, or real Keycloak authorization. Retain a small separate integration-test suite for those.
- Because GET `/login` creates a session in this test-only mode, the feature must remain limited to an
  isolated test environment. The runtime opt-in and network restriction are intentional safeguards.

## Test command

```sh
cargo test -p UserApi --features component-test-auth component_test -- --test-threads=1
```

The API integration test invokes `GET /login` with no special header and then tests `/isAuthenticated`,
the plugin catalog, and the dynamic `GET /getSnvCache` route using the issued cookie. An empty cache
may legitimately produce 404; the authentication check must not fail with 401/403/412.
