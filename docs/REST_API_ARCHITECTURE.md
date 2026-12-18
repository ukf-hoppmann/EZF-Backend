# REST API architecture

> Source snapshot: 4 December 2026. This document describes the current Rocket API and dynamic plugin routing in this repository.


> **Dependency source policy:** The nested `Plugin-Platform/Plugin-SDK` submodule and the immutable Git revision pinned by `Plugins/VariantFilter` both point to `ee994ace5f8f032edd3502354b949d148bfb5e54`. The root `Cargo.toml` patches the SDK Git URL to the local `PluginContracts` package. Its `DatabaseContracts` and `PluginAbi` dependencies are local sibling paths, so the backend root dependency graph resolves one source identity per SDK crate. The root `Cargo.lock` is the single authoritative lockfile for the backend workspace.

## 1. Architectural boundary

The REST API is split into a static application/API layer and manifest-driven plugin endpoints.

- `UserApi` owns Rocket, HTTP request/response translation, authentication guards, cookie/session policy, static endpoints, readiness and dynamic route mounting.
- `PluginHostInstance` owns plugin loading, registry/catalog, execution admission, plugin lifecycle and per-host capabilities.
- Domain plugins own business behavior and describe their HTTP surface through `PluginManifest` / `PluginEndpointDescriptor`.
- DataSource plugins own database-driver behavior and do not publish REST endpoints.
- `Plugin-Platform/Plugin-SDK/PluginContracts` defines the logical API and plugin contract; `PluginAbi` defines the binary boundary.

The runtime receives a fully constructed `PluginHostConfig`. It does not read `ApplicationConfig`, environment variables or a global Factory. Backend-specific environment translation is in `BackendSrv/src/plugin_host_config.rs`; `AppState` receives the resulting host instance and application services explicitly.


`Plugin-Platform` is a Git submodule with its own Cargo workspace and contains the runtime crates plus the nested `Plugin-SDK` submodule. The SDK packages have their own Cargo workspace. The backend root resolves SDK dependencies through local paths, including the root-level patch for VariantFilter.

## 2. Route groups and mounting

The static API is mounted in two route groups:

### Root-mounted routes

| Route | Purpose |
|---|---|
| `GET /login` | Normal OIDC login; in the debug-only `component-test-auth` build, the same GET route issues a synthetic test session |
| `GET /logout` | Logout and session cleanup |
| `GET /redirect` | Identity-provider callback |
| `GET /isAuthenticated` | Current session authentication state |
| `GET /healthz` | Liveness response (`ok`) |
| `GET /readyz` | Full application/plugin/database readiness |
| `OPTIONS /<_..>` | CORS/preflight catch-all |

### Base-path-mounted static routes

The following are mounted under the configured `MainConfig.baseUrlExtension` (normalized by the API):

| Route | Purpose |
|---|---|
| `GET /getLogout` | Logout action used by the frontend |
| `GET /getLogoutUrl` | Frontend/provider logout URL selection |
| `GET /version` | Backend version information |
| `GET /pluginCatalog` | Authenticated catalog of Domain plugins with endpoints |
| `GET /getLoginUrl` | OpenAPI-described static login URL endpoint |
| `POST /persistLogFromUi` | OpenAPI-described UI log endpoint |
| `GET /events` | Authenticated, session-scoped Server-Sent Events stream; uses `Last-Event-ID` for bounded replay |

Dynamic plugin endpoints are mounted under the same base path. The plugin manifest path itself is relative; a plugin must not bake the environment's base prefix into the route descriptor.

### Event stream and event distribution

`GET <base>/events` is an SSE transport adapter over `AppState`'s process-local `BackendEventHub`. The hub is transport-neutral and currently supports private session audiences (the default) and explicit user audiences. The route requires a valid `AuthenticateToken`; the resulting opaque session identifier is used to filter delivery. It deliberately does not run a separate Keycloak UMA permission check because a client can receive only events addressed to its own authenticated session.

The hub uses a bounded Tokio broadcast channel (128 live messages) and a bounded in-memory replay history (256 events, maximum JSON payload 32 KiB). SSE event IDs contain a process epoch and monotonically increasing sequence. On reconnect, Rocket's `Last-Event-ID` is checked against that epoch and the retained history. The server first emits a `stream.ready` checkpoint containing the latest process-local cursor. This checkpoint also closes the subscription/snapshot race on first connection. If a supplied cursor is invalid, belongs to a previous process, or is older than the retained history, it emits `resync_required` with a new checkpoint; the frontend must then reload authoritative state through REST. Slow consumers that overrun the broadcast channel receive the same signal with an advanced cursor, after which only newer live events are delivered. Heartbeats are emitted every 20 seconds. Logout closes all SSE streams for that opaque session immediately. Expired or revoked sessions close as soon as the session store detects and removes them; connections are also rotated after five minutes so the normal request guard revalidates the session on reconnect. The API lifecycle closes all remaining streams during shutdown.

Successful non-GET plugin operations publish a generic `plugin.operation.completed` event to the calling session. The event contains only the endpoint ID, route, HTTP method and status; it does not copy request bodies or plugin response payloads. Domain-specific events and long-running job progress remain future extensions of the transport-neutral publisher contract. `GET /events` is reserved and cannot be registered as a plugin GET route.

For a same-origin browser, use `new EventSource("<base>/events")`. For a cross-origin frontend, use `new EventSource(url, { withCredentials: true })` and ensure the frontend origin is included in the backend's `allowedOrigins`. The browser reconnects automatically and sends `Last-Event-ID`; on `resync_required`, refetch the current state via REST. Close the `EventSource` in response to `session_closed` or `server_shutdown`; re-run the normal login flow after `session_closed`. The server also rotates connections every five minutes to revalidate the session. Connect before an initial state fetch when the frontend needs to avoid a snapshot/subscription race.

Swagger UI (when enabled) is mounted under `<baseUrlExtension>/docs`; the OpenAPI JSON is available at `<baseUrlExtension>/openapi.json` according to the API route configuration.

## 3. Startup and route construction

`UserApi::ApiHelper::ApiStartUp::startApi` performs the following composition steps before serving traffic:

1. Receives an `AppState` that already contains the explicit `PluginHostInstance`.
2. Loads Domain/API libraries from the configured plugin root using `PluginLoadPolicy::optional_all()` and the host's typed runtime configuration.
3. Loads DataSource plugins from `<plugin_root>/database/<child-directory>`.
4. Requires that exactly one DataSource plugin can be selected. A missing or ambiguous data source is treated as a startup composition error.
5. Builds the active Domain API snapshot from successfully loaded Domain plugin manifests. PluginHost rebuilds this immutable snapshot under the same manager lock as its endpoint route index.
6. Verifies that every endpoint declared by an active Domain plugin has a route-index entry and that every endpoint-owning Domain plugin is healthy.
7. Builds the catalog and dynamic Rocket routes from the validated manifests.
8. Mounts static and dynamic routes and starts Rocket on its API thread.

There is no centrally maintained list of API paths. The PluginHost snapshot is the source of truth for the active Domain API surface. DataSource plugins and Domain plugins without endpoints are excluded. An empty or internally inconsistent active API snapshot blocks startup and `/readyz`.

Optional plugin load failures are reported. A plugin that fails before its manifest is accepted cannot contribute endpoints to the active snapshot; whether such a failure blocks startup is governed separately by `PluginLoadPolicy` (required versus optional). This distinction is intentional: the active snapshot describes what is loaded, not what was merely discovered on disk.

## 4. Dynamic endpoint contract

The current `PLUGIN_CONTRACT_VERSION` is **12**. It is distinct from:

- `PLUGIN_ABI_VERSION_V2 = 2` — binary dynamic-library ABI;
- PluginIpc protocol version `1.0` — host/worker message framing;
- SDK Cargo package version `1.0.8` — package release metadata.

A manifest includes plugin name, plugin package version, `PluginKind` (`Domain` or `DataSource`) and endpoint descriptors. An endpoint descriptor declares at least a stable ID, HTTP method, path, response media type and metadata used for request-body/query handling and OpenAPI. The host currently accepts manifest contract versions 8 through 12. The catalog validates contract version, normalized paths, duplicate plugin names, endpoint IDs and collisions by HTTP method plus path.

Endpoint authorization is declared on each `PluginEndpointDescriptor`: `permission_checked` performs the resource/scope UMA check without a process claim; `authenticated_only` requires a valid backend session and skips the additional UMA check (contract v10); `process_scoped` adds a claim from `pid`; and `template_scoped` uses `pid` as a template ID when `template=true`, otherwise resolves the process owning the process-value ID (contract v11). Optional endpoint-error display guidance (`display_handling`) is introduced in contract v12. Missing or unresolvable process IDs on scoped endpoints are denied; there is no configuration-based blacklist fallback.

Supported plugin HTTP methods are GET, POST, PUT, PATCH and DELETE. The current helper functions include `get` and `post`; endpoint descriptors can provide explicit query parameter and request-body metadata. A GET helper can describe the conventional `query` parameter. Special parameters such as `pid` are declared explicitly. The `post` helper defaults to `application/json` and a 2 MiB JSON body limit.

Limits from `PluginContracts::ApiContract`:

| Constant | Value | Meaning |
|---|---:|---|
| `JSON_BODY_LIMIT` | 2 MiB | Default JSON request body limit |
| `MAX_PLUGIN_REQUEST_BODY_BYTES` | 64 MiB | Maximum declared plugin request body |
| OpenAPI example cap | 128 KiB | Maximum example size |

A plugin body limit must be in the accepted range; the API rejects oversized bodies with `413`. A request whose content type does not satisfy the endpoint descriptor is rejected before plugin invocation.

## 5. Request lifecycle

For a dynamic plugin route, the effective request sequence is:

1. Rocket resolves the manifest-derived method/path route.
2. `AuthorizeToken` authenticates the request and constructs the authenticated user context. The browser cookie and provider tokens remain in `UserApi`.
3. The route checks the endpoint's declared content type and body limit. The plugin receives raw body bytes only within the declared bound.
4. The route builds `PluginPrincipal` and `PluginEndpointRequest` from the authenticated context and HTTP request metadata.
5. The API dispatch admission gate tries to acquire a permit before starting a blocking task. Saturation is rejected immediately rather than spawning a task that waits for capacity.
6. The blocking dispatch calls `PluginHostInstance::handle_loaded_endpoint` and validates the plugin response against the descriptor. This path uses the startup-loaded registry only; it does not initiate plugin discovery.
7. The neutral response is translated into a Rocket HTTP response.

The route adapter is in `UserApi/src/RestApi/DynamicApi/mod.rs`. Static authentication and routing code is in `UserApi/src/RestApi/StaticApi/mod.rs` and `UserApi/src/ApiHelper/RequestGuards/`. The authorization guard's internal process lookup and backend operations such as dataset transfer also use `handle_loaded_endpoint`; no request-execution path invokes plugin discovery.

### API dispatch admission versus runtime admission

There are two separate capacity boundaries:

- API dispatch gate: `EZF_API_PLUGIN_DISPATCH_CAPACITY`, default 32, bounded to 1–4096. It prevents creating excess `spawn_blocking` jobs before plugin dispatch.
- Plugin runtime limits: `PluginRuntimeConfig` (`worker_threads`, `max_concurrent_calls`, `queue_capacity`, timeouts), owned by the `PluginHostInstance`.

These values are not aliases. A request may be admitted by the API gate and subsequently be queued/rejected by the host runtime. Conversely, API admission can reject before a host runtime task is created.

## 6. Response and error semantics

`PluginEndpointResponse` represents status, content type, headers and body. The SDK provides helpers such as:

- `json(status, value)` for a JSON response;
- `no_content()` for HTTP 204 with an empty body;
- `redirect(location)` for HTTP 303 with `Location`.

A successful plugin response must use an accepted 2xx status or 303. A `204` must not contain a body. For other success responses, the content type must match the manifest's `produces` value. Plugin endpoint errors must use a 4xx or 5xx status and the structured `PluginEndpointError` contract. The optional `display_handling` object can provide frontend presentation guidance: `severity` is `info`, `warning` or `error`; `behavior` is `transient`, `dismissable` or `permanent`. The field is omitted when unset, and older error payloads without it remain readable. It is a semantic hint only; the frontend owns the popup implementation, interaction and timeout.

Do not represent failures as HTTP 200 with `null`, or with a successful response body that merely contains an error object. Use an actual HTTP error status and stable error code/message fields. The transport layer owns HTTP status mapping; plugin business logic should not depend on Rocket response types.

## 7. Authentication, principal and session lifecycle

`UserApi` owns OIDC/Keycloak login, cookie policy, session token storage, token refresh, authorization guards and logout. The plugin contract receives a `PluginPrincipal` with identity attributes and an opaque session identifier; it does not receive the browser cookie or raw provider token.

`UserApi/src/ApiHelper/SessionContext.rs` derives the plugin session identifier as SHA-256 over the raw session token, encoded Base64URL without padding. It is stable for the backend session but does not expose the original token.

On logout/session expiry, `PluginHostInstance::notify_session_closed` broadcasts a `PluginSessionContext` to loaded plugins. Plugins can implement `IPlugin::on_session_closed` to release session-owned resources. `VariantFilter` uses this to clear its session cache.

`GET /pluginCatalog` requires authentication and returns only manifests where `kind == Domain` and the endpoint list is non-empty. DataSource plugins are not presented as frontend API plugins.

## 8. Liveness and readiness

`GET /healthz` is a lightweight liveness endpoint and returns `ok`. It does not prove that plugins or the database are ready.

`GET /readyz` is the full readiness signal. It consumes the immutable active-Domain-API snapshot maintained by PluginHost. It returns HTTP `503` while shutdown is in progress, the active API registry is empty or inconsistent, an endpoint-owning Domain plugin is unhealthy, or the database probe fails. Once the API composition is valid, readiness calls `PluginHostInstance::check_database_readiness`, which issues `SELECT 1` through the single selected DataSource and requires exactly one row.

Database connectivity is intentionally not checked as a hard startup condition. The DataSource plugin must be loadable and unambiguous at startup, but SQL Server may become reachable later; `/readyz` remains `503` until the live query succeeds.

The readiness response reports `status`, `api_registry` (`ok`, `empty` or `inconsistent`), the active API endpoints with their owning plugin, missing route-index registrations, unhealthy active Domain plugins and database state. A plugin that fails before its manifest is accepted is not part of the active snapshot; required-versus-optional load policy handles that separate case. Do not use `/healthz` as a readiness probe.

## 9. OpenAPI

The plugin catalog drives dynamic OpenAPI operations from endpoint descriptors. This keeps route metadata in the same manifest that is validated by the host. The API adds static OpenAPI-described endpoints such as `getLoginUrl` and `persistLogFromUi`, then attaches plugin routes. Query parameters named `query` are marked multiline in the generated OpenAPI spec where appropriate.

Swagger UI is optional; the route and OpenAPI generation are implemented in `UserApi/src/ApiHelper/ApiStartUp.rs`. Updating a plugin descriptor should update the API surface documentation automatically; do not manually edit generated endpoint operations in an unrelated static file.

## 10. Current plugin API surface

| Plugin | Kind | Current routes |
|---|---|---|
| `PatientMaster` | Domain | `GET /getTableRowCount`, `GET /getPatientList`, `POST /persistPatient` |
| `ProcessTracker` | Domain | `GET /getTreeByProcessId`, `GET /getTreeByProcessValueId`, `GET /getProcessListById`, `GET /getProcessById`, `GET /getFormById`, `GET /getRecursiveFormById`, `GET /getFieldExtension`, `GET /getViewByProcessIdRowCount`, `GET /getViewByProcessId`, `POST /persistProcessTemplate`, `POST /persistProcessForm`, `POST /persistRecursiveProcessForm`, `GET /exportDataset`, `POST /importDataset` |
| `VariantFilter` | Domain | `GET /getSnvState`, `GET /getSnvTable`, `POST /filterSnvData`, `POST /loadSnvData` |
| `MolgenDB` | DataSource | No REST endpoints |

This table describes the checked-in plugin manifests; endpoint ownership is not inferred from a legacy static route map.


`GET /getTreeByProcessId` accepts a process-definition UUID as `pid` and an optional `includeInactives` flag (default `false`) to include the latest process/form/field definitions and relationships even when they are inactive while building the recursive template from `process_forms` and `form_form_fields`. Every `form_fields` entry exposes the field definition's `active` flag and includes ordered `enum_options` for enum fields (`id`, `option`, `position` and `active`). With `includeInactives=true`, the latest revision of each enum option is returned even when inactive; otherwise active options are returned. For fields with type `form`, `field_type` is omitted; the relationship is represented by `child_form_id` and `child_forms`. Template responses omit `form_value_id` and `parent_form_value_id` entirely because they are patient-instance identifiers. `GET /getTreeByProcessValueId` accepts a process-value UUID as `pid` and returns one JSON object for exactly that process instance with `process_id`, `process_value_id`, `process_name` and `current_step`. The object exposes `active` for the process instance; the process-definition activation flag is not returned. Root and child forms expose the `active` flag of their form definition; each returned `form_fields` entry exposes the `active` flag of its field definition, and returned field-option objects also expose `active`. Root forms expose `form_id`, `form_label`, `form_position` and their concrete `form_value_id`. A form includes `form_fields` only when it has at least one instantiated child form; the corresponding child forms are nested below their parent field and follow the same rule recursively. Each `child_forms` list is sorted by the `created_at` timestamp of the form-value instance in descending order (newest first). Forms without child instances remain flat and do not contain `form_fields`. Child forms contain their own `form_value_id` and the direct `parent_form_value_id`; root forms omit the parent key. Unknown process-value IDs return 404. The routes have separate contracts; neither uses a `template` query parameter.

## 11. Tests and source of truth

Useful current tests and commands:

```bash
cargo test -p UserApi
cargo test -p PluginHost --test dynamic_library_loader -- --test-threads=1
cargo test -p PluginWorker --test process_executor_integration -- --test-threads=1
cargo test -p PluginTestHost
```

Test names/targets may evolve; the source test modules are authoritative. API integration tests include public liveness/readiness routes, authenticated catalog behavior, dynamic route contracts and component-test auth behavior.

Primary source references:

- `Plugin-Platform/PluginHost/src/PluginManager/mod.rs` — atomic active Domain API snapshot and route-index rebuild; `UserApi/src/ApiHelper/ApiStartUp.rs` — plugin loading and route construction.
- `UserApi/src/ApiHelper/AppState.rs` — injected state and API dispatch gate.
- `UserApi/src/RestApi/DynamicApi/mod.rs` — dynamic route adapter.
- `UserApi/src/RestApi/StaticApi/mod.rs` — static routes and readiness.
- `UserApi/src/ApiHelper/RequestGuards/` — authentication/session policy.
- `Plugin-Platform/Plugin-SDK/PluginContracts/src/ApiContract.rs` — manifest, endpoint request/response and errors.
- `Plugin-Platform/PluginHost/src/PluginHostInstance/` — explicit runtime instance, catalog and lifecycle.
- `Plugins/*/src/Api/` — current plugin manifests and endpoint handlers.
