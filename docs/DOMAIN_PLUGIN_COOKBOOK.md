# Domain plugin cookbook

> Source snapshot: 4 December 2026. This guide follows the current SDK and host implementation. The current logical plugin contract is version 12; the binary ABI is V2.

## 1. What a Domain plugin is

A Domain plugin owns a business capability: its domain model, application/use-case logic, validation, persistence adapter and dynamic API endpoints. It is loaded by `PluginHostInstance` as a dynamic library and communicates with the host through `PluginContracts` / ABI V2.

A Domain plugin does **not** own Rocket routes, browser authentication, cookie policy, backend `ApplicationConfig`, or a concrete database driver. HTTP and session policy remain in `UserApi`; database execution is provided through the host's `DatabaseContracts` capability.

Current examples:

| Plugin | Responsibility | Manifest endpoints |
|---|---|---|
| `PatientMaster` | Patient master data and persistence | `GET /getTableRowCount`, `GET /getPatientList`, `POST /persistPatient` |
| `ProcessTracker` | Process templates, process/form data and datasets | `GET /getTreeByProcessId`, `GET /getTreeByProcessValueId`, `GET /getProcessListById`, `GET /getProcessById`, `GET /getFormById`, `GET /getRecursiveFormById`, `GET /getFieldExtension`, `GET /getViewByProcessIdRowCount`, `GET /getViewByProcessId`, `POST /persistProcessTemplate`, `POST /persistProcessForm`, `POST /persistRecursiveProcessForm`, `GET /exportDataset`, `POST /importDataset` |
| `VariantFilter` | Session-bound SNV data loading and filtering | `GET /getSnvState`, `GET /getSnvTable`, `POST /filterSnvData`, `POST /loadSnvData` |

## 2. Repository and crate shape

A plugin is built as a shared library (`cdylib`). The project workspace and current plugin crates use Rust Edition 2024. A typical internal structure is:

```text
MyDomainPlugin/
├── Cargo.toml
└── src/
    ├── lib.rs             # IPlugin implementation and ABI entry point
    ├── Api/               # manifest and endpoint dispatch
    ├── Application/       # use cases / orchestration
    ├── Domain/             # business types and rules
    ├── Adapters/           # database and external-system adapters
    └── Support/            # mapping / helper code
```

The exact layer folders depend on the domain. The important dependency direction is from endpoint/adapter code to application use cases and domain rules, not from domain logic to Rocket, `ApplicationConfig`, or a specific database driver.

A plugin's `Cargo.toml` should resolve `PluginContracts` from the same SDK source as the host. In this checkout, `Plugin-Platform` is a Git submodule and contains the nested `Plugin-SDK` submodule. Integrated backend crates use local SDK path dependencies; the root workspace patches the immutable Git dependency declared by `VariantFilter` to the same local `PluginContracts` package. Independent plugin repositories should continue to pin a reviewed immutable SDK commit. Do not load two independent copies of `PluginContracts`, `DatabaseContracts` or `PluginAbi` into one build graph.

### Current repository boundary and dependency alignment

`Plugin-Platform` is already a Git submodule with its own Cargo workspace. It contains `PluginHost`, `PluginExecutionCore`, `PluginIpc`, `PluginWorker`, `PluginTestHost` and the nested `Plugin-SDK` submodule. The SDK packages form their own Cargo workspace. `PluginTestHost` can inspect and execute plugins without starting `BackendSrv`.

The nested SDK submodule and the Git revision pinned in `Plugins/VariantFilter/Cargo.toml` are both at `ee994ace5f8f032edd3502354b949d148bfb5e54`. The backend root `Cargo.toml` patches that Git source to the local `PluginContracts` package; its sibling path dependencies ensure that `DatabaseContracts` and `PluginAbi` are also resolved locally. This removes duplicate SDK package identities from the integrated backend build while keeping VariantFilter independently buildable against its immutable Git pin. After changing the SDK, advance the nested submodule and VariantFilter pin together, regenerate the root lockfile, and inspect `cargo tree -d`.

## 3. Cargo package essentials

The library target must be a dynamic library, for example:

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
PluginContracts = { path = "../../Plugin-Platform/Plugin-SDK/PluginContracts" }
```

That path is illustrative for a plugin located in this repository. For an independent repository, use the SDK repository as a pinned Git dependency, following `Plugin-Platform/Plugin-SDK/README.md`.

Do not copy ABI structs or invent a second contract crate. Use `PluginContracts`, which re-exports the corresponding `PluginAbi` and `DatabaseContracts` types.

## 4. Implement IPlugin

The required lifecycle surface is the `PluginContracts::IPlugin::IPlugin` trait. A current entry point resembles:

```rust
use PluginContracts::{
    IPlugin::IPlugin,
    ApiContract::{
        PluginCancellation, PluginEndpointError, PluginEndpointRequest,
        PluginEndpointResponse, PluginHostServices, PluginManifest,
    },
    declare_plugin,
};

#[derive(Clone)]
pub struct MyDomainPlugin {
    loaded: bool,
}

impl IPlugin for MyDomainPlugin {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "MyDomainPlugin".to_owned()
    }

    fn on_load(&mut self) -> bool {
        self.loaded = true;
        true
    }

    fn on_unload(&mut self, _cancellation: &PluginCancellation) -> bool {
        self.loaded = false;
        true
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }

    fn manifest(&self) -> PluginManifest {
        Api::manifest()
    }

    fn handle_endpoint(
        &self,
        request: PluginEndpointRequest,
        cancellation: &PluginCancellation,
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        if cancellation.is_cancelled() {
            return Err(PluginEndpointError::new(
                499, "plugin_cancelled", "plugin call cancelled", None,
            ));
        }
        Api::handle(request)
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(MyDomainPlugin { loaded: false })
}

declare_plugin!(CreatePlugin);
```

The snippet is a shape example; adapt `Clone`, `Send`/`Sync`, state ownership and error handling to the actual plugin type. The `declare_plugin!` macro exports the V2 instantiation entry point expected by the host. Do not manually reproduce the ABI VTable.

`on_load_with_host` is the hook for host-provided capabilities. It has a default implementation that delegates to `on_load`; override it when database or other host services are needed. `on_session_closed` is optional and should release state belonging to a backend session. `on_destroy` is a separate lifecycle hook with a default implementation.

## 5. Describe endpoints in the manifest

Each API plugin returns a `PluginManifest` with `PluginKind::Domain` and a list of `PluginEndpointDescriptor`s. The current manifest contract constant is `PLUGIN_CONTRACT_VERSION = 12`.

Example:

```rust
use PluginContracts::ApiContract::{get, post, PluginKind, PluginManifest};

pub fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "MyDomainPlugin",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain,
    );
    manifest.endpoints = vec![
        get("My API", "get-items", "/getItems", "Returns items", None, false),
        post("My API", "persist-item", "/persistItem", "Persists an item", None),
    ];
    manifest
}
```

Endpoint IDs are stable identifiers within the plugin contract. Paths are normalized and validated by the catalog. The runtime detects duplicate plugin names, endpoint IDs and method/path route collisions. The HTTP route is composed beneath the backend's configured `baseUrlExtension`; a plugin should not hardcode that deployment prefix into its manifest path.

### Query and body metadata

- Use the `get` helper to describe GET endpoints. It can declare the conventional `query` parameter and whether it is required.
- For special parameters (for example `pid`), add explicit `PluginQueryParameterDescriptor`s.
- The `post` helper defaults to `application/json` and a 2 MiB body limit (`JSON_BODY_LIMIT`). Add request-body description/example metadata where useful.
- A custom body limit must be at least 1 byte and no more than 64 MiB (`MAX_PLUGIN_REQUEST_BODY_BYTES`).
- For long or structured query payloads, mark the query descriptor as multiline so the generated OpenAPI parameter reflects it.

Manifest metadata drives dynamic route registration and OpenAPI generation. Do not duplicate a second route table in `UserApi` for plugin endpoints.

### Endpoint authorization

Choose the authorization policy explicitly when an endpoint needs more than the default resource/scope check:

- `.permission_checked()` (default) checks the resource and HTTP scope through UMA without a process claim.
- `.authenticated_only()` requires an authenticated backend session and skips the additional UMA check (contract v10).
- `.process_scoped()` adds the process ID from the endpoint's `pid` query parameter to the UMA claim.
- `.template_scoped()` uses `pid` directly when `template=true`; otherwise the backend resolves the owning process from the supplied process-value ID.

The process- and template-scoped policies require contract v11. A missing or unresolved `pid` is denied; authorization is not inferred from a central endpoint blacklist.

## 6. Handle endpoint requests and responses

The host passes `PluginEndpointRequest`, which contains the endpoint ID, HTTP method, path/base-path information, raw query string, content type, body bytes and `PluginPrincipal`. It does not contain a Rocket request or browser cookie.

The API adapter is responsible for decoding query strings and JSON bodies, validating values, invoking application logic and mapping results to neutral responses.

Typical response helpers:

```rust
PluginEndpointResponse::json(200, &result)
PluginEndpointResponse::no_content()        // HTTP 204, empty body
PluginEndpointResponse::redirect(location)  // HTTP 303 with Location
```

Use `no_content()` for successful mutations that have no response representation. Do not encode an application error as `200` with a `null` body or an error-shaped success payload. Return a `PluginEndpointError` with a 4xx/5xx status for failures. The host/API validates the response against the endpoint descriptor: accepted success responses are 2xx or 303; a 204 response must have an empty body; non-204 content type must match `produces`; error statuses must be in the 400–599 range.

Keep user-facing messages distinct from internal diagnostic detail. The error contract supports a stable code, user message and optional detailed message. `PluginEndpointError::with_display_handling` can optionally attach frontend presentation guidance. `PluginEndpointDisplayHandling` contains `severity` (`Info`, `Warning`, `Error`) and `behavior` (`Transient`, `Dismissable`, `Permanent`); the wire values use snake_case. The field is absent from legacy payloads and omitted when unset. The frontend remains responsible for the concrete display, colors, icons, interaction and timeout duration. `PluginEndpointError::with_display_handling` can optionally attach frontend presentation guidance. `PluginEndpointDisplayHandling` contains `severity` (`Info`, `Warning`, `Error`) and `behavior` (`Transient`, `Dismissable`, `Permanent`); the wire values use snake_case. The field is absent from legacy payloads and omitted when unset. The frontend remains responsible for the concrete display, colors, icons, interaction and timeout duration.

## 7. Use the database capability

A Domain plugin that needs database access should capture the host-provided database capability during `on_load_with_host`:

```rust
fn on_load_with_host(&mut self, host: &PluginHostServices) -> bool {
    self.database = host.database;
    self.on_load()
}
```

Application or adapter code should issue `DatabaseContracts::DatabaseRequest` values through `PluginContracts::ApiContract::with_database_executor`. Only typed neutral requests/results cross the boundary. The plugin must not depend on `MolgenDB`, SQLx/Welds driver structs or the backend `DatabaseExecutor` implementation.

The host currently requires exactly one DataSource plugin per `PluginHostInstance`. A missing or ambiguous DataSource results in a database capability error. Do not assume a database connection is live merely because the plugin loaded; `/readyz` performs the `SELECT 1` probe.

## 8. Identity and session-scoped state

`PluginPrincipal` contains the authenticated identity fields and an opaque `session_id`. The `UserApi` derives this identifier as SHA-256/Base64URL from the raw session token. Plugins never receive the raw cookie value or provider tokens.

For session-bound caches, implement `on_session_closed(&PluginSessionContext, &PluginCancellation)` and use `context.session_id` as the cache key. Clean up on logout/expiry. Do not build a session cache keyed by username alone: one user can have different browser sessions, and username is not the session lifecycle key.

`VariantFilter` is the current example. Its session cache has policy-controlled idle TTL, session and byte bounds; in-flight entries are not evicted. It clears a session when the host sends the session-close callback.

## 9. Cancellation, concurrency and unload

ABI V2 supports cooperative per-call cancellation. Long operations should check the supplied cancellation token at safe interruption points, including between batches or long-running sub-operations. Do not assume an in-process native thread can be forcibly stopped safely.

The host manages admission, queueing, active calls and plugin lifecycle. During unload it stops admitting new calls, waits for in-flight work to quiesce, invokes lifecycle callbacks and then destroys the runtime/library. In-process callback timeouts request cancellation; the runtime remains registered until the callback actually returns. Process execution has worker-process cancellation/termination escalation, but a forced termination is reported as an unsuccessful unload outcome because cleanup may be incomplete.

Current default `PluginRuntimeConfig` values:

| Setting | Default |
|---|---:|
| Call timeout | 30 s |
| Unload wait timeout | 10 s |
| Lifecycle callback timeout | 10 s |
| Host worker threads | 16 |
| Maximum admitted calls | 32 |
| Queue capacity | 24 |

In-process effective parallelism is constrained by worker threads and admission limits. In process mode, each worker process executes one top-level IPC call at a time; multiple worker processes can run in parallel. `EZF_PLUGIN_PROCESS_WORKERS` sets the minimum process count (default `1`); `EZF_PLUGIN_PROCESS_MAX_WORKERS` sets the upper bound and defaults to the minimum when unset. Setting the maximum above the minimum enables automatic scale-up. Idle workers without session-affinity assignments can be retired after the configured idle period. Requests with the same non-empty session ID retain process affinity until session close. Each process owns an independent plugin instance; process-local state is not shared. A crashed worker is replaced; the failed in-flight request is not replayed.

## 10. Build, load and test

Build the plugin for the target platform:

```bash
cargo build --release -p MyDomainPlugin
```

Place the resulting shared library directly in the configured plugin root. The normal Domain plugin loader scans matching shared-library files at that root; it does not recursively discover arbitrary nested directories. The `database/` subdirectory convention is specific to DataSource loading.

Use the included test host to exercise a plugin without starting `BackendSrv`:

```bash
cargo build -p PluginTestHost -p PluginWorker
cargo run -p PluginTestHost -- inspect ./target/debug/libmy_domain_plugin.so
cargo run -p PluginTestHost -- call ./target/debug/libmy_domain_plugin.so \
  --request PluginTestHost/examples/request.json --executor in-process
cargo run -p PluginTestHost -- test ./target/debug/libmy_domain_plugin.so \
  --scenario ./PluginTestHost/examples/scenario.json --executor in-process
```

The CLI uses the same `PluginHostInstance`/execution core as the backend. Its `handle_loaded_endpoint` path deliberately avoids discovery fallback, which is useful for deterministic one-plugin tests. Scenarios can use a deterministic DatabaseContracts mock or explicitly load a live DataSource with `--database-plugin`.

For process mode, build the worker and configure an appropriate worker path and sandbox profile. The test host does not silently disable sandbox checks; `EZF_PLUGIN_ALLOW_UNCONFINED=1` is a development-only opt-in, not an enforced sandbox.

## 11. Current contract versions and source of truth

| Version identifier | Current value | Layer |
|---|---:|---|
| `PLUGIN_CONTRACT_VERSION` | 12 | Logical manifest/API contract |
| `PLUGIN_ABI_VERSION_V2` | 2 | Binary plugin ABI |
| PluginIpc protocol | 1.0 | Host/worker wire protocol |

These are independent version numbers. Do not increment or describe them as if they were interchangeable. The SDK package version `1.0.8` is a Cargo package version, not the logical contract version.

Primary references:

- `Plugin-Platform/Plugin-SDK/PluginContracts/src/IPlugin.rs`
- `Plugin-Platform/Plugin-SDK/PluginContracts/src/ApiContract.rs`
- `Plugin-Platform/Plugin-SDK/PluginAbi/src/lib.rs`
- `Plugin-Platform/Plugin-SDK/DatabaseContracts/src/lib.rs`
- `Plugin-Platform/PluginHost/src/PluginHostInstance/`
- `Plugin-Platform/PluginHost/src/PluginManager/`
- `Plugin-Platform/PluginTestHost/README.md` and `Plugin-Platform/PluginTestHost/examples/`
- `Plugins/PatientMaster/src/`, `Plugins/ProcessTracker/src/`, `Plugins/VariantFilter/src/`
