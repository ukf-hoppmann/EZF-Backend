# EZF-Backend

The EZF backend is a Rust service that exposes a Rocket-based REST API and loads application functionality from dynamic plugins. The backend process owns HTTP, authentication/session handling, application composition and the plugin-host instance. Domain plugins own their business use cases. A `DataSource` plugin owns the concrete database driver and connection lifecycle.

> **Source alignment:** This README describes the checked-in source tree. The plugin runtime is maintained in the `Plugin-Platform` Git submodule; the SDK is a nested Git submodule within it.

## Current source baseline

| Item                                | Current source value                                                                   |
| ----------------------------------- | -------------------------------------------------------------------------------------- |
| Root Cargo workspace                | `EZF-Backend`                                                                          |
| Rust edition                        | 2024                                                                                   |
| Workspace/backend package version   | `3.5.7`                                                                                |
| Plugin-Platform workspace version   | `1.0.3`                                                                                |
| Nested Plugin-SDK workspace version | `1.0.2`                                                                                |
| Plugin ABI                          | ABI V2 (`PLUGIN_ABI_VERSION_V2 = 2`)                                                   |
| Logical plugin contract             | `PLUGIN_CONTRACT_VERSION = 9` (host accepts legacy v8 manifests without `description`) |
| Host/worker IPC                     | protocol `1.0`                                                                         |
| Main runtime executor default       | `InProcess`                                                                            |
| Plugin runtime default limits       | 16 worker threads, 32 admitted calls, queue capacity 24 per plugin                     |
| API-to-plugin dispatch default      | 32 admitted calls per API process                                                      |

These versions describe different boundaries and must not be treated as one version number. The package versions of the currently checked-in plugins are listed below.

## Architecture and source dependencies

The following diagram shows the principal Cargo components and the dependency direction that exists in the manifests. It is a component/dependency view, not a deployment diagram.

```mermaid
flowchart TB
  subgraph APP[Backend application]
    BS["BackendSrv<br/>composition root and CLI"]
    UA["UserApi<br/>Rocket, static and dynamic REST"]
    INF["Infrastructure<br/>database bridge, identity and data transfer adapters"]
    UC["UseCases<br/>UserIdentity and DataTransfer"]
    AC["ApplicationConfig<br/>MainConfig and path helpers"]
    FC["FilterContracts<br/>filter request model"]
    BS --> UA
    BS --> INF
    BS --> UC
    BS --> AC
    UA --> INF
    UA --> UC
    UA --> AC
    UA --> FC
    UC --> FC
    INF --> UC
    INF --> AC
  end

  subgraph RUNTIME[Runtime crates in the root workspace]
    PH["PluginHost<br/>PluginHostInstance and PluginManager"]
    EC["PluginExecutionCore<br/>ABI V2 library execution"]
    IPC["PluginIpc<br/>versioned bounded frames"]
    PW["PluginWorker<br/>ezf-plugin-worker binary"]
    PH --> EC
    PH --> IPC
    PW --> EC
    PW --> IPC
  end
  subgraph TOOLS[Standalone developer tool]
    PTH["PluginTestHost<br/>ezf-plugin-test-host binary"]
  end
  BS --> PH
  UA --> PH
  INF --> PH
  PTH --> PH

  subgraph SDK[Plugin-SDK nested Git submodule; separate Cargo workspace]
    PC["PluginContracts<br/>manifest, endpoint and host-service contracts"]
    ABI["PluginAbi<br/>C-compatible ABI V2"]
    DC["DatabaseContracts<br/>typed database request/response"]
    PC --> ABI
    PC --> DC
  end
  UA --> PC
  PH --> PC
  PH --> ABI
  PH --> DC
  EC --> ABI
  PW --> PC
  PW --> ABI
  PW --> DC
  PTH --> PC
  PTH --> ABI
  PTH --> DC
  INF --> PC
  INF --> ABI
  INF --> DC

  subgraph PLUGINS[Dynamic plugin libraries]
    PM["PatientMaster<br/>Domain"]
    PT["ProcessTracker<br/>Domain"]
    VF["VariantFilter<br/>Domain"]
    MDB["MolgenDB<br/>DataSource"]
  end
  PM --> PC
  PM --> DC
  PM --> FC
  PT --> PC
  PT --> DC
  PT --> FC
  VF --> PC
  MDB --> PC
  MDB --> DC
```

### What the boundaries mean

| Component             | Responsibility in the current source                                                                                                                                |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `BackendSrv`          | Application composition root, command-line operations, startup and shutdown orchestration. It creates one explicit `PluginHostInstance` and passes it to consumers. |
| `UserApi`             | Rocket routes, authentication guards, session/cookie policy, static endpoints, manifest-driven dynamic routes, OpenAPI and readiness endpoints.                     |
| `Infrastructure`      | Registers the database callback on the host, provides the database capability bridge, and implements user-identity/data-transfer adapters.                          |
| `UseCases`            | Contains the current application use cases for `UserIdentity` and `DataTransfer`; patient master-data use cases live in the `PatientMaster` plugin.                 |
| `ApplicationConfig`   | Defines `MainConfig` and path helpers. It is not a global runtime configuration store.                                                                              |
| `PluginHost`          | Owns one host instance's plugin registry, catalog, endpoint index, DataSource selection, lifecycle and runtime calls.                                               |
| `PluginExecutionCore` | Shared ABI V2 dynamic-library construction/call/buffer execution core.                                                                                              |
| `PluginIpc`           | Protocol types and bounded framing helpers; it does not spawn processes or load plugins.                                                                            |
| `PluginWorker`        | Separate `ezf-plugin-worker` executable used by the process executor.                                                                                               |
| `PluginTestHost`      | Separate CLI binary for inspecting and exercising one plugin without starting `BackendSrv`.                                                                         |
| `Plugin-SDK`          | Public plugin-facing contracts and ABI definitions in the nested `Plugin-Platform/Plugin-SDK` Git submodule and its own Cargo workspace.                            |

The SDK is stored in the nested Git submodule `Plugin-Platform/Plugin-SDK` and has its own Cargo workspace. The backend consumes the SDK through local path dependencies. `Plugin-Platform` is itself a Git submodule with its own Cargo workspace; the backend root excludes the platform directory from automatic workspace discovery. The root workspace applies a `[patch]` override for the SDK Git URL so that `VariantFilter` resolves `PluginContracts` to this same local checkout.

The checked-in root Git submodules are `Plugin-Platform` and `Plugins/VariantFilter`; `Plugin-Platform` contains the nested `Plugin-SDK` submodule at commit `e7053b0e59b3345c006fcff4fa663eee3cc588d5`. `VariantFilter/Cargo.toml` pins its standalone SDK dependency to that same commit. In the backend root workspace, the `[patch]` entry in `Cargo.toml` redirects that Git dependency to `Plugin-Platform/Plugin-SDK/PluginContracts`; the redirected crate then uses its sibling path dependencies for `DatabaseContracts` and `PluginAbi`. Thus each SDK crate has one source identity in the root dependency graph.

## Application composition and startup

`BackendSrv/src/main.rs` is the composition root. The current order is:

1. Parse and validate CLI arguments; authorize operational CLI commands when applicable.
2. Translate environment settings in `BackendSrv/src/plugin_host_config.rs` into a typed `PluginHostConfig`.
3. Create an `Arc<PluginHostInstance>` from that configuration.
4. Call `Infrastructure::MainSetup::prepare_startup`, which registers the database executor/free-buffer callbacks on that host and reads `deployment/config.json` into `MainConfig`.
5. Pass the same host instance to CLI operations or to API startup. API state receives configuration and dependencies explicitly.

`PluginHostConfig` contains `plugin_root`, `PluginRuntimeConfig`, executor selection and `ProcessExecutorConfig`. `PluginHost` itself does not read `ApplicationConfig`, environment variables or a process-global factory. The environment-to-typed-config adapter is in `BackendSrv`.

### Plugin loading and API route construction

```mermaid
flowchart TD
  A[BackendSrv composition root] --> B[Build PluginHostConfig from environment]
  B --> C[Create PluginHostInstance]
  C --> D[Infrastructure registers database callback]
  D --> E[Load MainConfig and construct AppState]
  E --> F[UserApi startApi]
  F --> G[Load API/domain libraries from plugin_root]
  G --> H[Load DataSource libraries from plugin_root/database child directories]
  H --> I[Require exactly one selectable DataSource]
  I --> J[Resolve catalog; validate required endpoints and provider health]
  J --> K[Build Rocket dynamic routes and OpenAPI]
  K --> L[Launch API]
  L --> M[/healthz liveness]
  L --> N[/readyz full readiness plus SELECT 1]
```

API/domain libraries are discovered directly under the configured plugin root. DataSource libraries are discovered under each child directory of `<plugin_root>/database`. API startup uses `PluginLoadPolicy::optional_all()` for the general plugin scan, then separately loads the DataSource directories. Optional load failures are reported, but the startup gate still requires the configured API endpoint set, healthy endpoint providers and an unambiguous DataSource selection.

The host's catalog is built from plugin manifests. `PluginRouteFactory` creates one Rocket route for each manifest endpoint and extends OpenAPI from the same descriptors. The plugin route path is relative to the configured `MainConfig.baseUrlExtension`; plugins must not hard-code that application prefix into their manifest paths.

## HTTP surface and route mounting

The API has two mount locations. Authentication and liveness/readiness routes are mounted at `/`; the configured, normalized `MainConfig.baseUrlExtension` (called `<base>` below) is used for the frontend helper routes, dynamic plugin routes and OpenAPI. With the default base `/`, both locations resolve at the root.

| Mount         | Method and path                                           | Source behavior                                                                                                                                    |
| ------------- | --------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/`           | `GET /login`                                              | OIDC login entry point; in a debug build with `component-test-auth`, the same URL is handled by the synthetic component-test login implementation. |
| `/`           | `GET /logout`, `GET /redirect`, `GET /isAuthenticated`    | Authentication/session flow.                                                                                                                       |
| `/`           | `GET /healthz`, `GET /readyz`                             | Liveness and full readiness.                                                                                                                       |
| `/`           | `OPTIONS /<_..>`                                          | CORS preflight catch-all.                                                                                                                          |
| `<base>`      | `GET /getlogout`                                          | Frontend logout helper; the source route is lowercase.                                                                                             |
| `<base>`      | `GET /getLogoutUrl`, `GET /version`, `GET /pluginCatalog` | Logout URL, backend version and authenticated Domain-plugin catalog.                                                                               |
| `<base>`      | `GET /getLoginUrl`, `POST /persistLogFromUi`              | Static OpenAPI-described operations.                                                                                                               |
| `<base>`      | Plugin manifest routes                                    | Dynamically generated from loaded Domain-plugin manifests.                                                                                         |
| `<base>`      | `GET /openapi.json`                                       | Generated OpenAPI document.                                                                                                                        |
| `<base>/docs` | Swagger UI                                                | Mounted only when API startup enables Swagger.                                                                                                     |

The exact case of each path matters. In particular, the helper is currently `GET /getlogout` (all lowercase), while the other two logout-related paths are `/logout` and `/getLogoutUrl`.

## Dynamic request path and database capability

```mermaid
flowchart TD
  C[HTTP client] --> R[Rocket route generated from PluginManifest]
  R --> AU[AuthorizeToken guard]
  AU --> PR[Build PluginPrincipal]
  PR --> V[Validate content type and bounded request body]
  V --> G[AppState API dispatch semaphore]
  G --> S[Tokio spawn_blocking]
  S --> H[PluginHostInstance endpoint index]
  H --> X{PluginExecutorSelection}
  X -->|InProcess| IC[PluginExecutionCore in backend process]
  X -->|Process on Unix| PI[PluginIpc frames]
  PI --> W[ezf-plugin-worker]
  W --> PC[PluginExecutionCore in worker]
  IC --> D[Domain plugin handler]
  PC --> D
  D --> A[Plugin API / Application / Adapter]
  A --> DB[DatabaseContracts request via host capability]
  DB --> DS[PluginHost selected DataSource]
  DS --> MDB[MolgenDB DataSource]
  MDB --> SQL[Welds / Tiberius connector and MSSQL pool]
  SQL --> MSSQL[(Microsoft SQL Server)]
```

The diagram shows two distinct admission layers:

- `AppState` has an API-process semaphore (`EZF_API_PLUGIN_DISPATCH_CAPACITY`, default `32`, maximum `4096`). It rejects saturated requests before adding another blocking task to Tokio.
- Each plugin runtime has its own `PluginRuntimeConfig`: call timeout, unload/lifecycle timeouts, host worker threads, admitted-call limit and queue capacity. Defaults are 30 s, 10 s, 10 s, 16 threads, 32 admitted calls and queue capacity 24.

In in-process mode, calls can execute concurrently within the plugin runtime's worker/admission limits. The current process executor uses one worker process and a single-flight top-level IPC call path; increasing `worker_threads` does not increase parallel execution inside that one child process. The process executor currently uses Unix-domain sockets and is supported on Unix targets.

The database capability is selected by `PluginHostInstance` from loaded plugins whose manifest kind is `DataSource`. The current composition expects exactly one such plugin. Domain plugins send `DatabaseContracts` requests through the host capability; they do not link to or construct a MolgenDB connection.

## Plugin inventory and current API surface

| Plugin           | Package version | Kind         | Manifest endpoints | Role                                                                                                                |
| ---------------- | --------------: | ------------ | -----------------: | ------------------------------------------------------------------------------------------------------------------- |
| `PatientMaster`  |         `0.5.4` | `Domain`     |                  3 | Patient list, count and persistence. It is the fachlicher Eigentümer of patient master-data use cases.              |
| `ProcessTracker` |         `2.0.4` | `Domain`     |                 14 | Process definitions, patient process instances, forms, views, dataset import/export and recursive form persistence. |
| `VariantFilter`  |        `0.9.94` | `Domain`     |                  3 | Session-scoped SNV load/cache/filter operations.                                                                    |
| `MolgenDB`       |         `2.1.0` | `DataSource` |                  0 | MSSQL implementation of the neutral database contract.                                                              |

All manifest endpoints are registered dynamically. The API startup readiness list in `UserApi/src/ApiHelper/ApiStartUp.rs` contains 20 method/path contracts: 3 PatientMaster routes, 14 ProcessTracker routes and 3 VariantFilter routes. Both process-tree routes (`GET /getTreeByProcessId` and `GET /getTreeByProcessValueId`) are startup-required.

### Required API method/path contracts

| Plugin         | Required routes                                                                                                                                                                                                                                                                                                                                                                                    |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| PatientMaster  | `GET /getTableRowCount`, `GET /getPatientList`, `POST /persistPatient`                                                                                                                                                                                                                                                                                                                             |
| ProcessTracker | `GET /getTreeByProcessId`, `GET /getTreeByProcessValueId`, `GET /getProcessListById`, `GET /getProcessById`, `GET /getFormById`, `GET /getRecursiveFormById`, `GET /getFieldExtension`, `GET /getViewByProcessIdRowCount`, `GET /getViewByProcessId`, `GET /exportDataset`, `POST /importDataset`, `POST /persistProcessTemplate`, `POST /persistProcessForm`, `POST /persistRecursiveProcessForm` |
| VariantFilter  | `GET /getSnvCache`, `POST /filterSnvData`, `POST /loadSnvData`                                                                                                                                                                                                                                                                                                                                     |

The required list is based on method and path lookup in the catalog, not a hard-coded plugin-name check. The health of every plugin that owns one of those routes is also checked.

## Health, readiness and shutdown

- `GET /healthz` is a public liveness endpoint and returns `ok`. It does not perform a database probe.
- `GET /readyz` checks required route presence, health of their owning plugins and a live database-readiness query through the selected DataSource. The database probe executes `SELECT 1` and expects one row. A temporary database outage returns `503`; a later probe can recover without restarting the API.
- Startup validates API/plugin composition and DataSource cardinality but deliberately defers the live SQL connectivity check to `/readyz`.
- The API lifecycle fairing marks `AppState` as shutting down and attempts plugin unload/shutdown during Rocket shutdown. CLI-only operations perform their own explicit plugin shutdown before exit.

## Plugin artifact layout

The deployment scripts and current deployment tree use this layout (library suffix depends on the OS):

```text
deployment/
├── config.json
├── debug/
│   └── plugins/
│       ├── libPatientMaster.<dylib|so|dll>
│       ├── libProcessTracker.<dylib|so|dll>
│       ├── libVariantFilter.<dylib|so|dll>
│       └── database/
│           └── MolgenDB/
│               ├── libMolgenDB.<dylib|so|dll>
│               ├── config.json
│               └── database.ini
└── release/
    └── plugins/ ...
```

The default plugin root is derived by `ApplicationConfig::plugin_root_dir()` from `EZFBACKEND_HOME` and the build profile (`deployment/debug/plugins` or `deployment/release/plugins`). `EZF_PLUGIN_ROOT` overrides the path at the backend composition root. MolgenDB's `config.json` and `database.ini` must remain beside its library because the plugin resolves its own directory through host services.

## Build and test

Run commands from the repository root. Initialize both Git submodules before building:

```bash
git submodule update --init --recursive
```

Useful package-level commands:

The backend root workspace uses the root `Cargo.lock`. `Plugin-Platform` is a separate Cargo workspace with its own `Plugin-Platform/Cargo.lock`; the nested `Plugin-SDK` is excluded from both and owns its own workspace. When changing dependencies or SDK source pins, regenerate and review the lockfile for the workspace being changed, then inspect its dependency graph with `cargo tree -d`. Root-workspace CI and release builds should use `--locked`; Docker builds should not run `cargo update`. The member-level `Infrastructure/Cargo.lock`, `UseCases/Cargo.lock` and `UserApi/Cargo.lock` are not selected by commands run from the backend root workspace.

```bash
# Backend binary and its dependencies
cargo build -p BackendSrv --locked

# Dynamic plugin libraries
cargo build -p PatientMaster -p ProcessTracker -p MolgenDB -p VariantFilter --locked

# Process worker (it is also a member of the backend root workspace)
cargo build -p PluginWorker --locked

# Standalone PluginTestHost belongs to the separate Plugin-Platform workspace
cargo build --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost --locked

# Backend root-workspace unit and integration tests
cargo test --workspace --locked

# Platform workspace tests (run from the backend root)
cargo test --manifest-path Plugin-Platform/Cargo.toml --workspace --locked
```

Some integration tests are intentionally ignored unless deployed plugin libraries and a reachable MSSQL database are available. `MolgenDB` tests that only cover config parsing/placeholder behavior can run without the production database. Build each dynamic plugin as a `cdylib`; deployment scripts copy the resulting libraries and plugin-local config assets into the layout above.

For the reusable runtime components, see the [Plugin-Platform overview](Plugin-Platform/README.md). The standalone test host belongs to that separate workspace; see [`PluginTestHost/README.md`](Plugin-Platform/PluginTestHost/README.md). It supports `inspect`, `call` and scenario-based `test` commands, database mocks, and an explicitly configured live DataSource mode.

## Current source-level contract notes

These are documented as they exist in the source and should not be mistaken for desired API design:

1. **PatientMaster request-body drift:** `Plugins/PatientMaster/src/Api/mod.rs` currently documents and shows a `LoadRequest { patient_ids }` payload for `POST /persistPatient`, while the handler deserializes `WrapupPatient` with `is_new` and `patient_core`. The handler's deserialization is the executed behavior; both manifest body description and example need a source correction.
2. **ProcessTracker export/import query handling:** `GET /exportDataset` is registered with the GET descriptor and `POST /importDataset` with the POST helper. Both handlers currently obtain `path`/`data` from the `query` contract and do not deserialize `request.body`; callers must follow the query-based handler behavior.
3. **SDK source identity:** the root workspace redirects `VariantFilter`’s pinned Git dependency to the checked-out SDK submodule. When updating the SDK, advance the nested SDK submodule and the immutable `VariantFilter` pin together, then regenerate and review the backend root `Cargo.lock`. The separate Plugin-Platform workspace uses `Plugin-Platform/Cargo.lock`.
4. **Database config fields:** `MolgenDB` deserializes several compatibility/configuration fields that are not consumed by the current connector path. See [`Plugins/Database/MolgenDB/README.md`](Plugins/Database/MolgenDB/README.md) for the field-by-field behavior.

## Further documentation

- [REST API architecture](docs/REST_API_ARCHITECTURE.md)
- [Database plugin architecture](docs/DATABASE_PLUGIN_ARCHITECTURE.md)
- [Domain plugin cookbook](docs/DOMAIN_PLUGIN_COOKBOOK.md)
- [Component-test authentication](docs/COMPONENT_TEST_AUTH.md)
- [ProcessTracker plugin](Plugins/ProcessTracker/README.md)
- [PatientMaster plugin](Plugins/PatientMaster/README.md)
- [MolgenDB DataSource plugin](Plugins/Database/MolgenDB/README.md)
- [Plugin Platform](Plugin-Platform/README.md)
- [Plugin SDK](Plugin-Platform/Plugin-SDK/README.md)
- [Standalone PluginTestHost](Plugin-Platform/PluginTestHost/README.md)
- [Plugin Worker](Plugin-Platform/PluginWorker/README.md)
