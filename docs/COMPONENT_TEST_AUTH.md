# Component-test authentication (Selenium)

> Source snapshot: 8 December 2026. This document describes the implementation in this repository, not a production authentication mode.

## Purpose and boundary

The `component-test-auth` Cargo feature lets a Selenium/browser test use the frontend's existing login navigation while the backend creates a synthetic, server-side session. It replaces the normal `GET /login` route only in a debug build with the feature enabled. It does not introduce a second bootstrap endpoint, a custom header, an API key, or a frontend change.

The feature is deliberately separate from the normal OIDC/Keycloak login. It does not test provider redirects, authorization-code exchange, LDAP, token refresh, or real Keycloak/UMA decisions.

## Enable the test mode

From the backend workspace root:

```bash
export EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN=1
cargo run -p BackendSrv --features component-test-auth -- -s
```

Two independent conditions are required:

1. The `component-test-auth` Cargo feature must be enabled.
2. `EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN` must equal `1` at runtime.

The implementation is compiled only under `cfg(all(feature = "component-test-auth", debug_assertions))`. A release build therefore does not contain this route implementation, even if the environment variable is set. Without runtime opt-in, the test login route refuses the request and does not issue a session cookie.

When `EZF_COMPONENT_TEST_AUTH_AUTO_LOGIN=1` is set, BackendSrv also provisions the database identity for the synthetic principal before loading the API plugins and starting Rocket. It first ensures the configured system user exists, then inserts or updates the dedicated `component-test` user through the existing `UserIdentity::UserService` persistence path. The operation is idempotent across backend restarts. If the database plugin or either user-persistence operation fails, API startup is aborted with a clear error; the server does not start in a partially provisioned test state. No manual SQL setup is required.

This provisioning is subject to the same compile-time feature and debug-build gate as the synthetic login. Merely setting the environment variable on a normal backend build does not create users. The `-s` argument in the example enables Swagger UI and is optional; it does not activate component-test authentication.

## Client restriction

By default, the request must come from a loopback peer and use an allowed local Host name: `localhost`, a `.localhost` name, or a loopback IP address. The exact checks are implemented by `component_test_client_is_allowed` in `UserApi/src/RestApi/StaticApi/mod.rs`.

`EZF_COMPONENT_TEST_AUTH_ALLOW_NON_LOOPBACK=1` bypasses the loopback/Host restriction for a dedicated Selenium container or isolated test network. It does not bypass the runtime opt-in. Do not expose this mode on an untrusted or shared network: any client admitted by the configured restriction can obtain the synthetic test identity.

## Browser flow

1. Build and start the backend with the feature and runtime opt-in.
2. Open the ordinary frontend and use its normal Login action.
3. The browser calls the same `GET /login` entry point used by the UI. In this build it creates a random server-side test session and sets `sid_token`.
4. The response redirects to the configured frontend URL. The cookie is HttpOnly, uses the configured Secure policy, SameSite=Lax and a 30-minute lifetime.
5. The browser continues to use ordinary `/isAuthenticated`, `/pluginCatalog` and dynamic plugin routes. The normal route guards still run; only the synthetic session skips the OIDC/UserInfo/Keycloak UMA checks.
6. Logout removes the synthetic server-side session and clears the cookie. Expiry also removes the session and triggers plugin session-close notification.

The cookie contains only an opaque session token. No access token, refresh token or identity-provider credential is created or returned.

## Synthetic principal

The identity is defined by the backend, not supplied by the browser:

| Field | Value |
|---|---|
| `user_id` | `component-test,component-test` |
| username | `component-test` |
| given name | `Selenium` |
| family name | `Component Test` |
| database row | `users.username = component-test,component-test` |
| groups | configured groups from `oiusergroupkeys`; fallback `MV/ComponentTest` |
| lifetime | 30 minutes |

Group parsing is performed server-side from `oiusergroupkeys` (semicolon-separated configuration; the first segment is skipped). If no usable groups remain, the fallback group is used. This is a deliberately broad test identity, not a least-privilege user.

## Interaction with plugins

`UserApi` owns the browser cookie and raw backend session token. Plugins receive only a stable opaque session identifier derived as SHA-256 plus Base64URL without padding. They do not receive the cookie or raw session token.

On logout or expiry, the backend broadcasts `PluginSessionContext` to the loaded plugins. A plugin can implement `IPlugin::on_session_closed` to release session-scoped state. `VariantFilter`, for example, clears its cached session data in this callback.

The plugin catalog remains authenticated and continues to filter to `Domain` manifests with non-empty endpoint lists. The feature does not turn DataSource plugins into browser-visible API plugins.

## Tests

Run the focused tests serially because the tests modify process environment variables:

```bash
cargo test -p UserApi --features component-test-auth component_test -- --test-threads=1
```

The API test uses `GET /login` without a special request, then checks `/isAuthenticated`, `/pluginCatalog` and a dynamic `GET /getPatientList` request with the issued cookie. The test does not require a particular business response from the patient-list endpoint; it asserts only that the request is not rejected by the authentication/authorization guards (`401`, `403` or `412`).

## Distinguish from backend-capacity tests

`backend-capacity-test` is a separate debug-only feature in `AuthenticateToken`. It supplies a synthetic principal for a narrow backend capacity-test scenario; it is not the browser `GET /login` feature and must not be documented or enabled as a substitute for `component-test-auth`.

## Implementation references

- `BackendSrv/Cargo.toml` and `UserApi/Cargo.toml` — feature wiring.
- `BackendSrv/src/main.rs` and `BackendSrv/src/functions.rs` — startup-time database-user provisioning.
- `UserApi/src/ApiHelper/component_test_identity.rs` — shared synthetic/database identity contract.
- `UserApi/src/RestApi/StaticApi/mod.rs` — conditional `GET /login` route and client restriction.
- `UserApi/src/ApiHelper/RequestGuards/AuthenticateManager.rs` — synthetic session store, expiry and logout removal.
- `UserApi/src/ApiHelper/RequestGuards/AuthenticateToken.rs` — authentication guard integration.
- `UserApi/src/ApiHelper/RequestGuards/CookiePolicy.rs` — cookie policy.
- `UserApi/src/ApiHelper/SessionContext.rs` — opaque plugin session identifier and lifecycle notification.
- `UserApi/src/Tests/ApiTests.rs` — end-to-end route tests.
