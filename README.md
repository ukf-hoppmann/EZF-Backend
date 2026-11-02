# EZF-Backend

[Deutsche Dokumentation](README_DE.md) · [REST API architecture](docs/REST_API_ARCHITECTURE.md) · [Database plugin architecture](docs/DATABASE_PLUGIN_ARCHITECTURE.md) · [PatientMaster ownership](docs/PATIENT_MASTER_OWNERSHIP.md)

`EZF-Backend` is a modular Rust backend for patient, process, form, view, dataset, and genetic-variant data. The service combines a Rocket REST API with OIDC authentication through Keycloak, server-side sessions, Keycloak UMA authorization, a domain-neutral database-plugin contract, and dynamically loaded domain/data-source plugins.

This README is a current-state documentation snapshot of the supplied project archive, reviewed against the source tree and manifests on **2026-10-09**.

> [!CAUTION]
> **Do not deploy the supplied archive unchanged.** The archive contains environment-specific configuration and credential material, including Rocket secret material, database credential files, and a GHCR login helper. Treat all credentials found in the archive or its history as exposed: rotate them, remove them from source control/image context, and inject secrets at runtime through a protected secret mechanism.

## Contents

- [Project status](#project-status)
- [Architecture](#architecture)
- [Plugin architecture](#plugin-architecture)
- [Domain Plugin Cookbook](#domain-plugin-cookbook)
- [Database boundary and migration status](#database-boundary-and-migration-status)
- [REST API](#rest-api)
- [Authentication and authorization](#authentication-and-authorization)
- [Sessions and plugin session cleanup](#sessions-and-plugin-session-cleanup)
- [Configuration](#configuration)
- [Build and deployment](#build-and-deployment)
- [Administrative CLI](#administrative-cli)
- [Caching and runtime limits](#caching-and-runtime-limits)
- [Testing](#testing)
- [Operational notes and known limitations](#operational-notes-and-known-limitations)
- [Project structure](#project-structure)
- [Further documentation](#further-documentation)
- [License](#license)

## Project status

| Area                                          | Current state                                                                      |
| --------------------------------------------- | ---------------------------------------------------------------------------------- |
| Workspace version                             | `3.5.0`                                                                            |
| Rust edition                                  | `2024`                                                                             |
| HTTP framework                                | Rocket `0.5.1`                                                                     |
| Executable                                    | `BackendSrv`                                                                       |
| Listener                                      | `0.0.0.0:8081` by the supplied `Rocket.toml`                                       |
| Root API prefix                               | `/` in the supplied templates                                                      |
| Authentication feature used by release script | `login_required`                                                                   |
| Swagger support                               | compiled into `UserApi`; exposed when `BackendSrv` is started with Swagger enabled |
| Stable plugin ABI                             | V2, constructor symbol `InstantiateV2`                                             |
| Logical plugin contract                       | version `7`                                                                        |
| API-required endpoint contracts               | catalog-resolved REST endpoints declared by plugin manifests                       |
| Database plugin currently implemented         | `MolgenDB` (`DataSource`)                                                          |
| Plugin call timeout default                   | `30 s`                                                                             |
| Plugin unload timeout default                 | `10 s`                                                                             |
| Plugin lifecycle callback timeout default     | `10 s`                                                                             |
| Per-plugin admitted-call limit default        | `32`                                                                               |
| Session cookie                                | `sid_token`                                                                        |

Plugin package versions are independently managed and currently are:

| Plugin           | Package version | Kind        |
| ---------------- | --------------: | ----------- |
| `ProcessTracker` |         `2.0.0` | Domain      |
| `VariantFilter`  |         `0.9.8` | Domain      |
| `MolgenDB`       |         `2.1.0` | Data source |

There is **no `Onkostar` or `Panels` crate in the current workspace**. Older documentation that mentions them describes an earlier project state.

### Build-script versioning

The root workspace and non-plugin packages use the workspace release version. `set_enviro.sh` intentionally leaves plugin package versions unchanged, so plugin releases remain author-managed.

The shell build scripts also modify Cargo manifests and can generate `.bak` files. Always inspect the resulting diff after running a build script.

## Architecture

The design separates the HTTP/security platform from dynamically loaded domain functionality and from concrete database technology.

```mermaid
flowchart LR
    Client[Browser / API client] --> API[UserApi / Rocket]
    Operator[Operator / CLI] --> Backend[BackendSrv]

    subgraph Service[Backend process]
        API --> Auth[OIDC + sessions + UMA]
        API --> Static[Static API]
        API --> Dynamic[Dynamic plugin routes]
        Backend --> Host[PluginHost]
        Host --> Catalog[PluginCatalog]
        Auth --> UI[UseCases / UserIdentity]
        UI --> Infra[Infrastructure]
        Dynamic --> Host
    end

    subgraph Plugins[Dynamic plugins]
        Host --> PM[PatientMaster]
        Host --> PT[ProcessTracker]
        Host --> VF[VariantFilter]
        Host --> MDB[MolgenDB]
    end

    Infra -->|DatabaseContracts / registered DB callback| MDB
    PM -->|HostServices DB capability| Host
    PT -->|DatabaseContracts + compatibility paths| MDB
    VF -->|DatabaseContracts| MDB
    MDB --> SQL[(Microsoft SQL Server)]
    Auth <--> KC[Keycloak]
    KC <--> IDP[Optional upstream IdP / LDAP-ADFS boundary]
```

### Responsibility boundaries

| Component           | Responsibility                                                                                                                          |
| ------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `BackendSrv`        | startup, configuration bootstrap, CLI dispatch, plugin preload, import/export and connection-test commands                              |
| `UserApi`           | Rocket routes, authentication/authorization guards, session handling, CORS, static API, dynamic route bridge, OpenAPI/Swagger           |
| `UseCases`          | user-identity persistence contract and dataset-transfer application service; no patient master-data service                             |
| `Infrastructure`    | composition root, UserIdentity/DataTransfer adapters, and shared database-capability wiring                                             |
| `PluginContracts`   | Rust-side plugin SDK, logical plugin manifest, endpoint model, catalog, database capability and session context                         |
| `PluginAbi`         | stable C-compatible ABI V2, buffer ownership, cancellation callbacks, host services and plugin vtable                                   |
| `PluginHost`        | dynamic library loading, manifest validation, catalog registration, bounded execution, health/readiness, quiescing, unload and destroy  |
| `DatabaseContracts` | neutral database requests/results/errors; no application-specific DTOs                                                                  |
| `MolgenDB`          | technical Microsoft SQL Server plugin that executes neutral database requests                                                           |
| `PatientMaster`     | patient list/count/persistence domain use cases, query/filter semantics, patient models, SQL mapping, and patient REST manifest         |
| `ProcessTracker`    | process/form/view/dataset domain application services exposed through endpoint contracts                                                |
| `VariantFilter`     | session-scoped SNV loading, cache retrieval and filtering                                                                               |
| `ApplicationConfig` | configuration value types and runtime path helpers; `MainConfig` is loaded by startup and passed explicitly rather than stored globally |

## Plugin architecture

### ABI V2 boundary

The dynamic library boundary is intentionally C-compatible. Rust trait objects and Rust-owned containers do not cross the library boundary.

ABI V2 provides:

- constructor symbol `InstantiateV2`
- versioned `PluginHostServicesV2` and `PluginVTableV2`
- explicit `AbiSlice` and allocator-neutral `AbiBuffer`
- explicit plugin-owned `free_buffer`
- bounded payload validation (`64 MiB` maximum ABI buffer)
- cooperative cancellation callbacks for endpoint, database, session, unload, and destroy operations
- panic isolation on the host side

The logical plugin manifest is contract version `7`. It contains plugin name/version/kind and endpoint descriptors including HTTP method, path, query parameters, body limits, content type and OpenAPI metadata.

### Loading policy

API startup discovers plugins without naming concrete implementations. The core API declares its required REST endpoint contracts; ownership is resolved from the loaded plugin catalog. Other discovered plugins remain optional unless a stricter policy is supplied.

Discovery/loading produces a structured report containing:

- requested plugin root
- canonicalized discovered libraries
- successfully loaded plugins
- already-loaded paths
- load failures with required/optional classification

Catalog registration validates manifest conflicts before the plugin is made visible through the runtime catalog. A registration failure rolls back the loaded instance/library instead of leaving a partially registered plugin behind.

### Concurrency and lifecycle

Each loaded plugin has its own bounded runtime gate.

With **InProcessExecutor**, plugin operations can execute concurrently up to `min(worker_threads, max_concurrent_calls)`. `max_concurrent_calls` is the admission limit for executing and waiting calls, not the number of execution threads.

The current **ProcessExecutor** uses exactly one worker process and a single-flight IPC gate. Therefore, at most **one plugin operation executes inside the child process at a time**, regardless of `worker_threads` or `max_concurrent_calls`. Other admitted calls may wait in the runtime queue or at the IPC gate while occupying host runtime resources. The health snapshot reports `max_parallel_plugin_calls` separately: `min(worker_threads, max_concurrent_calls)` in in-process mode and `1` in the current process mode. Actual parallel process execution would require multiple worker instances or a multiplexed execution protocol.

Unload is a quiescing protocol:

1. mark the plugin as stopping;
2. cooperatively cancel admitted calls;
3. wait for active calls to drain up to the unload timeout;
4. run `on_unload` on the lifecycle worker;
5. run `destroy` only after successful `on_unload`;
6. detach the plugin and library only after successful destruction.

The host **never kills a plugin thread and never invalidates plugin memory while code may still be executing**. A lifecycle timeout leaves the runtime registered in `Stopping` until the callback actually returns, allowing a safe retry.

### Health and readiness

Plugin health exposes the states `Loading`, `Ready`, `Degraded`, `Stopping`, `Failed`, and `Unloaded` together with active-call and failure counters.

`plugin_host.check_readiness()` fails whenever a loaded plugin is not `Ready`; the backend calls it on its explicitly owned host instance.

API startup validates the required API endpoint contracts and plugin health, and confirms that exactly one DataSource plugin is registered. It deliberately does not probe SQL Server: in container environments the API process can start before the database container is ready. The HTTP `/readyz` endpoint verifies the required API endpoint providers and performs a read-only database connectivity probe; it returns `503` while the database is unavailable and can turn healthy on a later probe. `/healthz` is a lightweight liveness endpoint and returns `ok` without authentication, so a temporary database startup delay does not cause the API process to be restarted as unhealthy.

## Domain Plugin Cookbook

This cookbook is the practical, end-to-end recipe for creating a new **Domain Plugin from scratch** in `EZF-Backend`. It is intentionally written as a sequence of concrete implementation steps so that a developer who has not worked on the plugin framework before can follow it from the first REST API idea to a tested, loadable application plugin.

The examples use a fictitious plugin called `CaseNotes`. The name is only an example; replace it with the real business capability you are implementing.

### The target architecture

A new domain capability should normally follow this path:

```text
HTTP request
    |
    v
UserApi / dynamic route bridge
    |
    |  auth + authorization + request limits
    v
PluginHost
    |
    |  ABI V2 + timeout + cancellation + runtime gate
    v
Domain Plugin
    |
    +--> Api           REST request/response mapping
    |
    +--> Application   use-case / business orchestration
    |
    +--> Domain        business rules and domain types
    |
    +--> Adapters      ports to external systems
    |       |
    |       v
    |   DatabaseContracts
    |       |
    |       v
    |   MolgenDB / another DataSource plugin
    |
    v
PluginEndpointResponse
```

The most important rule is the separation of concerns:

> **The Domain Plugin owns business behavior. The DataSource plugin owns database technology. `UserApi` owns HTTP/security plumbing. `PluginHost` owns dynamic-library lifecycle and execution safety.**

A domain plugin should therefore not create Rocket routes, should not embed a concrete MSSQL connection factory, and should not put business rules into its endpoint manifest.

### Step 1 — Start with the business capability, not with Rust

Write down the capability in one sentence:

```text
CaseNotes allows authenticated users to read the current summary of a case
and create a note attached to that case.
```

Then define the use cases before creating files:

| Use case           | Input                | Output        | Side effect    |
| ------------------ | -------------------- | ------------- | -------------- |
| `get_case_summary` | `case_id`            | `CaseSummary` | none           |
| `create_case_note` | `case_id`, note text | `CaseNote`    | database write |

At this stage answer four questions:

1. What is the business operation?
2. What input is required and what is optional?
3. What invariants must always hold?
4. Which external dependencies are needed?

The answers become the Application and Domain layers. The REST API is only one delivery mechanism for those use cases.

### Step 2 — Define the REST API contract

Define the API before writing the implementation.

For this example:

| Method | Path              | Endpoint ID        | Request        | Response           |
| ------ | ----------------- | ------------------ | -------------- | ------------------ |
| GET    | `/getCaseSummary` | `get-case-summary` | query `caseId` | JSON `CaseSummary` |
| POST   | `/createCaseNote` | `create-case-note` | JSON body      | JSON `CaseNote`    |

Decide the HTTP semantics explicitly:

```text
GET  /getCaseSummary?caseId=<UUID>
POST /createCaseNote
```

Example request body:

```json
{
  "case_id": "11111111-1111-1111-1111-111111111111",
  "text": "Follow-up appointment requested."
}
```

Example response:

```json
{
  "case_id": "11111111-1111-1111-1111-111111111111",
  "note_id": "22222222-2222-2222-2222-222222222222",
  "text": "Follow-up appointment requested."
}
```

Define failure behavior at the same time. A useful minimum is:

| HTTP status | Meaning                                         |
| ----------: | ----------------------------------------------- |
|       `400` | malformed or invalid input                      |
|       `401` | unauthenticated; normally handled by `UserApi`  |
|       `403` | unauthorized; normally handled by `UserApi`/UMA |
|       `404` | requested domain object does not exist          |
|       `409` | business conflict, when applicable              |
|       `500` | unexpected plugin/server failure                |

Do not invent a private REST framework inside the plugin. The framework already provides `PluginEndpointRequest` and `PluginEndpointResponse`.

### Step 3 — Create the plugin crate

Create the directory:

```text
Plugins/CaseNotes/
```

Add it to the workspace in the root `Cargo.toml`:

```toml
[workspace]
members = [
    # ...existing members...
    "Plugins/CaseNotes",
]
```

Start with this `Cargo.toml`:

```toml
[package]
name = "CaseNotes"
version = "0.1.0"
edition = "2024"
license = "MIT OR Apache-2.0"
description = "Case notes domain plugin"

[dependencies]
DatabaseContracts = { path = "../../DatabaseContracts" }
PluginContracts = { path = "../../PluginContracts" }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
uuid = { version = "1", features = ["serde", "v4"] }

[lib]
crate-type = ["cdylib"]
```

Use `rlib` as well when the plugin has in-process tests that benefit from importing the library as a normal Rust crate, as `VariantFilter` currently does.

### Step 4 — Create the project layers

Use a layout like this:

```text
Plugins/CaseNotes/
├── Cargo.toml
├── README.md
├── README_DE.md
├── src/
│   ├── lib.rs
│   ├── Api/
│   │   └── mod.rs
│   ├── Application/
│   │   ├── mod.rs
│   │   ├── case_summary.rs
│   │   └── case_notes.rs
│   ├── Domain/
│   │   ├── mod.rs
│   │   └── case.rs
│   ├── Adapters/
│   │   ├── mod.rs
│   │   └── Reading/
│   │       └── Molgen.rs
│   └── Support/
│       └── mod.rs
└── sql/
    ├── get_case_summary.sql
    └── create_case_note.sql
```

The directory names are conventions, not additional framework requirements. The important part is the responsibility split.

### Step 5 — Define domain types and invariants

Put business concepts in `Domain/`, not in the REST layer.

Example:

```rust
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CaseId(pub Uuid);

#[derive(Debug, Clone)]
pub struct CaseSummary {
    pub case_id: CaseId,
    pub title: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct CaseNote {
    pub note_id: Uuid,
    pub case_id: CaseId,
    pub text: String,
}

impl CaseNote {
    pub fn new(note_id: Uuid, case_id: CaseId, text: String) -> Result<Self, String> {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Err("note text must not be empty".to_owned());
        }
        if text.len() > 4000 {
            return Err("note text must not exceed 4000 characters".to_owned());
        }
        Ok(Self { note_id, case_id, text })
    }
}
```

The rule is simple:

> If a rule is true regardless of HTTP, SQL, or the UI, it belongs in the Domain/Application side.

### Step 6 — Define the application service

Create one application function per meaningful use case.

Example public shape:

```rust
pub fn get_case_summary_with(
    source: &dyn CaseSummarySource,
    user_id: &str,
    case_id: Uuid,
) -> Result<CaseSummary, CaseSummaryError> {
    source.get_summary(user_id, case_id)
}
```

For persistence:

```rust
pub fn create_case_note_with(
    writer: &dyn CaseNoteWriter,
    user_id: &str,
    input: CreateCaseNote,
) -> Result<CaseNote, CreateCaseNoteError> {
    let note = CaseNote::new(input.note_id, input.case_id, input.text)?;
    writer.create_note(user_id, &note)?;
    Ok(note)
}
```

Notice what is missing: no Rocket request type, no `PluginEndpointRequest`, no MSSQL types, and no ABI code.

This makes the application service unit-testable without loading a dynamic library or starting a database.

### Step 7 — Define adapter traits (ports)

The application layer should depend on a small trait that describes what it needs.

```rust
pub trait CaseSummarySource: Send + Sync {
    fn get_summary(
        &self,
        user_id: &str,
        case_id: Uuid,
    ) -> Result<CaseSummary, String>;
}

pub trait CaseNoteWriter: Send + Sync {
    fn create_note(
        &self,
        user_id: &str,
        note: &CaseNote,
    ) -> Result<(), String>;
}
```

This is the critical seam between business behavior and technical persistence.

### Step 8 — Implement the database adapter with `DatabaseContracts`

The adapter translates the application's need into a neutral database request.

Example query:

```rust
use DatabaseContracts::{
    DatabaseRequest,
    DatabaseParameter,
    DatabaseType,
    DatabaseValue,
    QueryRequest,
    ResultColumn,
};
use PluginContracts::ApiContract::execute_database_query;

const SQL: &str = include_str!("../../sql/get_case_summary.sql");

pub struct MolgenCaseSummarySource;

impl CaseSummarySource for MolgenCaseSummarySource {
    fn get_summary(
        &self,
        _user_id: &str,
        case_id: Uuid,
    ) -> Result<CaseSummary, String> {
        let request = DatabaseRequest::Query(QueryRequest {
            statement: SQL.to_owned(),
            parameters: vec![DatabaseParameter::new(DatabaseValue::Uuid(case_id))],
            columns: vec![
                ResultColumn::new("case_id", DatabaseType::Uuid),
                ResultColumn::new("title", DatabaseType::Text),
                ResultColumn::new("status", DatabaseType::Text),
            ],
        });

        let result = execute_database_query(request, "get_case_summary")?;
        let row = result.rows.first().ok_or_else(|| "case not found".to_owned())?;

        let case_id = match row.get("case_id") {
            Some(DatabaseValue::Uuid(value)) => *value,
            _ => return Err("invalid case_id returned by database".to_owned()),
        };

        let title = match row.get("title") {
            Some(DatabaseValue::Text(value)) => value.clone(),
            _ => return Err("invalid title returned by database".to_owned()),
        };

        let status = match row.get("status") {
            Some(DatabaseValue::Text(value)) => value.clone(),
            _ => return Err("invalid status returned by database".to_owned()),
        };

        Ok(CaseSummary {
            case_id: CaseId(case_id),
            title,
            status,
        })
    }
}
```

This keeps the database implementation behind the neutral contract. The domain plugin does not know whether the host eventually routes the request to Microsoft SQL Server, another database plugin, or a test double.

For write operations, use `DatabaseRequest::Execute` and `execute_database_statement` / `execute_database_statement_result`.

### Step 9 — Add SQL as adapter assets

Keep SQL next to the adapter that owns it:

```sql
SELECT
    case_id,
    title,
    status
FROM Cases
WHERE case_id = ?;
```

For every SQL operation document:

- expected parameters and order;
- expected result columns and `DatabaseType`;
- whether zero rows is valid;
- whether the statement is read-only or mutating;
- expected transaction/consistency assumptions.

Do not leak SQL result shape directly into the HTTP response. The adapter maps database rows to domain/application types first.

### Step 10 — Define the plugin REST manifest

In `Api/mod.rs`, describe every endpoint in the plugin manifest.

```rust
use PluginContracts::ApiContract::{
    PluginEndpointDescriptor,
    PluginQueryParameterDescriptor,
    PluginKind,
    PluginManifest,
};

const TITLE: &str = "Case notes";

pub(crate) fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "CaseNotes",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain,
    );

    manifest.endpoints = vec![
        PluginEndpointDescriptor::get("get-case-summary", "/getCaseSummary")
            .query_parameter(
                PluginQueryParameterDescriptor::required("caseId")
                    .documented("Case UUID")
                    .example("11111111-1111-1111-1111-111111111111"),
            )
            .documented(
                TITLE,
                "Returns the summary of a case",
                Some("Reads the current case summary"),
            ),
        PluginEndpointDescriptor::post("create-case-note", "/createCaseNote")
            .json_body(2 * 1024 * 1024)
            .documented(
                TITLE,
                "Creates a note for a case",
                Some("Creates and persists a case note"),
            )
            .request_body_description("CreateCaseNote payload")
            .request_body_example(serde_json::json!({
                "case_id": "11111111-1111-1111-1111-111111111111",
                "text": "Follow-up appointment requested."
            })),
    ];

    manifest
}
```

The exact convenience helper you choose must still produce a valid `PluginEndpointDescriptor`. For custom query/body definitions, build the descriptor with `PluginEndpointDescriptor::get()` / `post()` and then add query parameters, request-body metadata, examples, and documentation.

The manifest is not decorative metadata. It is the source from which the dynamic API and OpenAPI integration know what the plugin exposes.

### Step 11 — Implement the endpoint handlers

The endpoint handler should do only four things:

```text
parse request -> validate transport input -> call application function -> map result to HTTP response
```

Example:

```rust
pub(crate) fn handle(
    request: PluginEndpointRequest,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-case-summary" => get_case_summary(&request),
        "create-case-note" => create_case_note(&request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}
```

GET example:

```rust
fn get_case_summary(
    request: &PluginEndpointRequest,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let raw = request.raw_query.as_deref().unwrap_or("");
    let case_id = /* parse caseId from query and validate UUID */;

    let source = MolgenCaseSummarySource;
    let summary = get_case_summary_with(
        &source,
        &request.principal.user_id,
        case_id,
    )
    .map_err(|error| {
        PluginEndpointError::not_found(
            "case_not_found",
            "The case could not be found",
            error.to_string(),
        )
    })?;

    PluginEndpointResponse::json(200, &summary)
}
```

POST example:

```rust
#[derive(Debug, Deserialize)]
struct CreateCaseNoteRequest {
    case_id: Uuid,
    text: String,
}

fn create_case_note(
    request: &PluginEndpointRequest,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let input: CreateCaseNoteRequest = serde_json::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_case_note_request",
                "The case note request is invalid",
                error.to_string(),
            )
        })?;

    let writer = MolgenCaseNoteWriter;
    let note = create_case_note_with(
        &writer,
        &request.principal.user_id,
        input.into(),
    )
    .map_err(|error| {
        PluginEndpointError::internal(
            "case_note_persistence_failed",
            "The case note could not be created",
            error.to_string(),
        )
    })?;

    PluginEndpointResponse::json(201, &note)
}
```

Keep endpoint parsing code small. UUID parsing, JSON validation, and HTTP error mapping belong here; business rules belong in Domain/Application.

### Step 12 — Wire the database capability into the plugin

The plugin receives host capabilities in `on_load_with_host`.

Use the established pattern:

```rust
#[derive(Default, Clone)]
pub(crate) struct CaseNotes {
    loaded: bool,
    database_executor: Option<PluginDatabaseCapability>,
}
```

Then:

```rust
fn on_load_with_host(&mut self, host: &PluginHostServices) -> bool {
    self.database_executor = host.database;
    self.on_load()
}
```

And in the endpoint bridge:

```rust
PluginContracts::ApiContract::with_database_executor(
    self.database_executor,
    || Api::handle(request),
)
```

Within the adapter, call `execute_database_query(...)` or `execute_database_statement(...)`. The current cancellation context is propagated through this database capability automatically.

A domain plugin must not construct a process-global database connection directly when the neutral plugin database capability is available.

### Step 13 — Implement the plugin entry point and ABI V2 export

Your `src/lib.rs` should implement `IPlugin` and use the existing export macro.

```rust
use PluginContracts::{
    declare_plugin,
    IPlugin::IPlugin,
    ApiContract::{
        PluginCancellation,
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginHostServices,
        PluginManifest,
        PluginDatabaseCapability,
    },
};

impl IPlugin for CaseNotes {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "CaseNotes".to_owned()
    }

    fn on_load(&mut self) -> bool {
        self.loaded = true;
        true
    }

    fn on_load_with_host(&mut self, host: &PluginHostServices) -> bool {
        self.database_executor = host.database;
        self.on_load()
    }

    fn on_unload(&mut self, _cancellation: &PluginCancellation) -> bool {
        self.loaded = false;
        self.database_executor = None;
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
                499,
                "plugin_cancelled",
                "plugin call cancelled",
                None,
            ));
        }

        PluginContracts::ApiContract::with_database_executor(
            self.database_executor,
            || Api::handle(request),
        )
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(CaseNotes::default())
}

declare_plugin!(CreatePlugin);
```

`declare_plugin!(CreatePlugin)` is important: it publishes the stable **ABI V2 constructor symbol `InstantiateV2`** through the SDK macro. Do not create a private, ad-hoc FFI interface for your plugin.

### Step 14 — Treat the principal and session as security boundaries

The endpoint receives a sanitized `PluginPrincipal` containing:

```text
user_id
username
given_name
family_name
groups
session_id
```

Do not expect the raw browser cookie, JWT, refresh token, or Keycloak client secret inside the plugin.

Use:

```rust
request.principal.user_id
request.principal.groups
request.principal.session_id
```

for domain logic that genuinely needs those values.

If the plugin owns session-scoped state, implement `on_session_closed()` and clear only the plugin's own state. Use the opaque session identifier; never store the raw session cookie as a cache key.

### Step 15 — Make long-running work cancellation-aware

Every endpoint receives `PluginCancellation`.

Check it before expensive work and at natural iteration boundaries:

```rust
if cancellation.is_cancelled() {
    return Err(PluginEndpointError::new(
        499,
        "plugin_cancelled",
        "plugin call cancelled",
        None,
    ));
}
```

For database operations, use `PluginContracts::ApiContract::execute_database(...)` / the typed helpers so the active cancellation context crosses the database capability boundary.

Do not try to spawn detached work that outlives the plugin call unless its lifetime is explicitly owned and quiesced by the plugin lifecycle.

### Step 16 — Add the plugin to deployment/discovery

The runtime discovers plugins from its plugin root. For the normal source-build staging workflow, domain plugins are placed directly below:

```text
deployment/<debug-or-release>/plugins/
```

Database plugins are placed below a database-specific directory:

```text
deployment/<debug-or-release>/plugins/database/<PluginName>/
```

For a new `CaseNotes` domain plugin, your staged file will normally look like:

```text
deployment/release/plugins/libCaseNotes.<ext>
```

Update the build/staging script if the plugin is part of the standard product distribution. Do not silently rely on a developer-local copy of a DLL/SO/DYLIB.

### Step 17 — Decide whether the plugin is required

The host supports required and optional loading.

Use required loading only when the backend cannot serve its intended API without that plugin.

For example, the current API startup requires the REST endpoint contracts used by the built-in application flows. The providing plugin is resolved from the manifest catalog, so the application layer does not need a concrete plugin name. A new independent capability can remain optional during initial rollout.

Remember:

> A plugin being technically loadable is not the same as the API being ready.

A required plugin must load, register successfully, and reach `Ready` before `/readyz` can succeed.

### Step 18 — Write tests in layers

Do not make the dynamic-library test your only test.

#### 18.1 Domain tests

Test invariants without any plugin host or database:

```rust
#[test]
fn note_text_must_not_be_empty() {
    let result = CaseNote::new(
        Uuid::new_v4(),
        CaseId(Uuid::new_v4()),
        "   ".to_owned(),
    );

    assert!(result.is_err());
}
```

#### 18.2 Application tests

Use fake adapters:

```rust
struct FakeSource;

impl CaseSummarySource for FakeSource {
    fn get_summary(
        &self,
        user_id: &str,
        case_id: Uuid,
    ) -> Result<CaseSummary, String> {
        assert_eq!(user_id, "user-1");
        Ok(CaseSummary {
            case_id: CaseId(case_id),
            title: "Example".to_owned(),
            status: "open".to_owned(),
        })
    }
}
```

This proves the application function does not contain accidental infrastructure coupling.

#### 18.3 API/manifest tests

Verify:

- endpoint IDs are unique;
- paths are correct;
- HTTP methods are correct;
- required query parameters are declared;
- request body limits are declared;
- OpenAPI metadata is present where needed;
- invalid payloads map to the intended HTTP error.

#### 18.4 Host integration tests

Use a real `cdylib` fixture to prove:

- the library loads through the real ABI boundary;
- `InstantiateV2` works;
- the manifest crosses the boundary;
- endpoint execution works;
- concurrent calls are bounded;
- timeout/cancellation propagates;
- unload waits for in-flight work;
- `on_unload` and `destroy` preserve safe retry semantics.

The existing `PluginHost/tests/` fixtures are the model for this level of testing.

**Parallelism depends on the executor:** `InProcessExecutor` can execute up to `min(worker_threads, max_concurrent_calls)` plugin operations concurrently. The current `ProcessExecutor` uses one worker process and a single-flight IPC gate, so effective plugin-operation parallelism is `1`. In both modes, `max_concurrent_calls` limits admitted calls; in process mode it does not describe effective parallelism. Health diagnostics expose `max_parallel_plugin_calls` separately.

#### 18.5 Database integration tests

Use a disposable non-production database with a known schema. Test the adapter and actual SQL separately from general plugin lifecycle tests.

### Step 19 — Verify the complete request path manually

After implementation, walk through one request from the outside in:

```text
GET /getCaseSummary?caseId=...
        |
        v
Rocket route generated from plugin manifest
        |
        v
UserApi authenticates + authorizes
        |
        v
PluginEndpointRequest created
        |
        v
PluginHost::handle_endpoint
        |
        v
ABI V2 -> CaseNotes::handle_endpoint
        |
        v
Api::get_case_summary
        |
        v
Application::get_case_summary_with
        |
        v
Adapters::MolgenCaseSummarySource
        |
        v
DatabaseContracts::DatabaseRequest::Query
        |
        v
Host database capability
        |
        v
MolgenDB
        |
        v
Microsoft SQL Server
        |
        v
DatabaseContracts::ResultSet
        |
        v
Domain/Application mapping
        |
        v
PluginEndpointResponse JSON
        |
        v
HTTP response
```

If you cannot draw this path clearly, the plugin is probably mixing responsibilities.

### Step 20 — Add documentation before calling the plugin finished

Every production plugin should ship with:

```text
Plugins/<PluginName>/README.md
Plugins/<PluginName>/README_DE.md
```

At minimum document:

- purpose and business responsibility;
- plugin kind and package version;
- REST endpoints and request/response examples;
- application functions/use cases;
- domain invariants;
- database dependencies;
- cache/session behavior;
- environment/build requirements;
- test commands;
- operational limits;
- compatibility expectations.

### A complete minimal checklist

Use this as the pull-request checklist for every new domain plugin:

```text
[ ] Business capability is defined in use-case terms
[ ] REST methods, paths, payloads, responses and errors are defined
[ ] Plugin crate is a workspace member
[ ] crate-type includes cdylib
[ ] Domain types/rules are separated from transport code
[ ] Application services are callable without Rocket or SQL types
[ ] Adapter traits are defined at the application boundary
[ ] Database access uses DatabaseContracts
[ ] SQL is isolated in adapter-owned assets
[ ] No direct MSSQL connection factory is embedded in the domain plugin
[ ] Manifest declares all endpoints and OpenAPI metadata
[ ] Api::handle maps endpoint IDs to handlers
[ ] IPlugin is implemented
[ ] declare_plugin!(CreatePlugin) is present
[ ] on_load_with_host receives required host capabilities
[ ] cancellation is checked for long-running operations
[ ] session-scoped state implements on_session_closed when needed
[ ] deployment/staging location is defined
[ ] required/optional loading policy is intentional
[ ] domain unit tests exist
[ ] application adapter tests exist
[ ] manifest/API tests exist
[ ] real ABI integration coverage exists
[ ] database integration coverage exists where applicable
[ ] English and German README files exist
```

### Common mistakes to avoid

**Mistake: putting business logic in `Api/mod.rs`.** Keep request parsing there, but call an application function for the actual use case.

**Mistake: calling SQL directly from an endpoint handler.** The handler should call the application service; the application service should call an adapter.

**Mistake: making the domain plugin open a direct MSSQL connection.** Use `DatabaseContracts` and the host database capability so database technology stays in a data-source plugin.

**Mistake: adding Rocket routes to the plugin.** The plugin manifest describes routes; `UserApi` mounts them dynamically.

**Mistake: leaking authentication material across the plugin boundary.** The plugin gets a sanitized principal, not raw cookies or tokens.

**Mistake: ignoring cancellation.** A timeout at the host does not safely terminate arbitrary Rust code. Plugin operations have to cooperate.

**Mistake: introducing a second function/protocol dispatch layer beside the endpoint contract.** REST ownership should be resolved directly from `(method, path)` endpoint definitions.

**Mistake: making the plugin globally stateful by default.** Prefer request-local/domain state. If session state is necessary, make ownership and cleanup explicit and bounded.

### The golden rule

When in doubt, keep this sequence intact:

```text
REST contract
   -> endpoint adapter
   -> application use case
   -> domain rules
   -> technical adapter
   -> DatabaseContracts / external port
   -> infrastructure plugin
```

That sequence is what makes a domain plugin independently testable, dynamically loadable, replaceable at the infrastructure boundary, and safe to evolve without turning the plugin into a second copy of `UserApi` or the database implementation.

## Database boundary and migration status

The target architecture keeps application/domain behavior outside the database plugin:

```text
UseCases / Plugin Application Service
        |
        v
Application Port / Adapter
        |
        v
DatabaseContracts
        |
        v
PluginHost
        |
        v
MolgenDB
        |
        v
Microsoft SQL Server
```

`DatabaseContracts` defines neutral `DatabaseRequest` values (`Query` and `Execute`), typed parameters, declared result columns, result sets, execution results, and categorized database errors.

### PatientMaster ownership

`PatientMaster` is the domain owner of `GET /getPatientList`, `GET /getTableRowCount`, and `POST /persistPatient`. The plugin owns endpoint validation, filter semantics, patient domain models, use-case orchestration, SQL assets, and mapping between patient types and neutral `DatabaseContracts` results. `UserApi` only publishes plugin manifests as HTTP routes and applies session/authentication/authorization policy. `MolgenDB` provides technical database execution and does not know patient-specific semantics.

User persistence is a separate `UserIdentity` concern: `UseCases::UserIdentity` defines that application contract and `Infrastructure::UserIdentity` supplies the concrete adapter. Do not infer ownership from the fact that patient and user data share database tables.

### DatasetTransfer

Dataset import/export is now exposed through `UseCases::DataTransfer::Application::DatasetTransferService`. `BackendSrv` uses the application service directly; PluginHost endpoint construction and response handling live in the `Infrastructure::DataTransfer` adapter. `UserApi` is no longer part of the CLI command path.

### ProcessTracker migration status

The following REST flows currently use ProcessTracker-local application services and neutral database adapters:

- `/getTreeByProcessId`
- `/getProcessListById`
- `/getProcessById`
- `/getFormById`
- `/getRecursiveFormById`
- `/getFieldExtension`
- `/getViewByProcessIdRowCount`
- `/getViewByProcessId`
- `/exportDataset`

Their adapters own the relevant SQL assets, construct typed `DatabaseContracts` requests, validate UUID-based identifiers where applicable, and invoke `IPlugin::execute_database`.

Legacy function/protocol dispatch has been removed. Plugin REST ownership is resolved exclusively from endpoint contracts.

## REST API

All HTTP/security concerns remain in `UserApi`. Dynamic domain plugins provide endpoint descriptors; they do not create Rocket routes themselves.

### Static endpoints

| Method | Path                | Purpose                                                                      |
| ------ | ------------------- | ---------------------------------------------------------------------------- |
| GET    | `/login`            | starts the OIDC login flow                                                   |
| GET    | `/redirect`         | OIDC callback                                                                |
| GET    | `/logout`           | redirects out of the login/session flow                                      |
| GET    | `/getlogout`        | logout helper route                                                          |
| GET    | `/isAuthenticated`  | reports authentication state                                                 |
| GET    | `/healthz`          | liveness probe                                                               |
| GET    | `/readyz`           | readiness probe for plugins + database                                       |
| GET    | `/version`          | backend version                                                              |
| GET    | `/pluginCatalog`    | JSON list of manifests for Domain plugins that declare at least one endpoint |
| GET    | `/getLoginUrl`      | configured login URL                                                         |
| GET    | `/getLogoutUrl`     | configured logout URL                                                        |
| GET    | `/getTableRowCount` | patient row count                                                            |
| GET    | `/getPatientList`   | patient list                                                                 |
| POST   | `/persistPatient`   | patient persistence                                                          |
| POST   | `/persistLogFromUi` | UI log message                                                               |

The supplied templates use `/` as the root `baseUrlExtension`. A different prefix is normalized and applied to the API mount and Swagger/OpenAPI server metadata.

### ProcessTracker endpoints

| Method | Path                           | Purpose                                                                            |
| ------ | ------------------------------ | ---------------------------------------------------------------------------------- |
| GET    | `/getTreeByProcessId`          | active process instances and their recursive form trees by process definition UUID |
| GET    | `/getProcessListById`          | process templates or patient processes                                             |
| GET    | `/getProcessById`              | one process template or process instance                                           |
| GET    | `/getFormById`                 | one template or process form                                                       |
| GET    | `/getRecursiveFormById`        | recursive child-form data                                                          |
| GET    | `/getFieldExtension`           | dynamic field-extension values                                                     |
| GET    | `/getViewByProcessIdRowCount`  | process-view row count                                                             |
| GET    | `/getViewByProcessId`          | process-oriented patient view                                                      |
| POST   | `/persistProcessTemplate`      | persist a process template                                                         |
| POST   | `/persistProcessForm`          | persist a process form                                                             |
| POST   | `/persistRecursiveProcessForm` | persist a recursive process form                                                   |
| POST   | `/exportDataset`               | export process datasets                                                            |
| POST   | `/importDataset`               | import process datasets                                                            |

### VariantFilter endpoints

| Method | Path             | Purpose                                                                           |
| ------ | ---------------- | --------------------------------------------------------------------------------- |
| POST   | `/loadSnvData`   | load SNV data for one or more unique patient UUIDs into the current session cache |
| GET    | `/getSnvCache`   | return SNV data cached for the current session                                    |
| POST   | `/filterSnvData` | filter the current session's SNV cache with typed `FilterSettings`                |

### Dynamic API request hardening

For each dynamic route, `UserApi`:

1. authenticates and authorizes the request;
2. validates the declared content type;
3. enforces the endpoint-specific request-body limit;
4. constructs a sanitized `PluginPrincipal`;
5. forwards the request to `PluginHost`;
6. validates plugin status/content type/headers before generating the HTTP response.

OpenAPI is generated from the static endpoints plus the loaded plugin catalog. A plugin that declares an endpoint collision is rejected before the combined API is mounted.

## Authentication and authorization

### OIDC / Keycloak

The backend implements an OIDC Authorization Code flow through Keycloak. `preferredidp` may be supplied as a Keycloak `kc_idp_hint`.

The identity source is configurable through `oiidentitysource`:

- `keycloak` / `kc`: direct Keycloak identity mode
- `auto` / `hybrid` / `mixed`: try the Keycloak-brokered LDAP/ADFS boundary first, then fall back to direct Keycloak identity mode
- another configured value selects the LDAP-boundary branch in the current implementation; avoid relying on permissive parsing and use the documented values explicitly

JWT validation uses OIDC discovery metadata and JWKS-backed signature verification. Audience/issuer checks are applied according to the active identity mode.

### Sessions

The browser holds an opaque `sid_token` cookie. Server-side session state contains the backend-side token material and expiration information.

The plugin boundary receives only a sanitized principal:

- user ID
- username
- first/family name
- groups
- opaque `session_id`

The raw session cookie, JWTs, identity-provider access/refresh tokens, and Keycloak secrets do not cross the plugin boundary.

### UMA authorization

Protected requests use the `AuthorizeToken` guard. Whitelisted resources bypass UMA; resource-related checks derive UMA permission claims from the authenticated user's configured groups and the request query parameters.

Read/write/delete scopes are separated when evaluating UMA permissions.

The authorization configuration is held in `authorization_lists` and therefore remains deployment-specific.

## Sessions and plugin session cleanup

When a backend session is discarded or expires, `UserApi` can notify loaded plugins through `PluginSessionContext`.

`VariantFilter` implements `on_session_closed()` and removes only its own session-scoped SNV cache entry. The session identifier is an opaque digest rather than the raw cookie value.

This prevents plugin cache state from surviving a server-side session removal and avoids exposing browser credentials to dynamic libraries.

## Configuration

Startup expects the main configuration at:

```text
$EZFBACKEND_HOME/deployment/config.json
```

The project provides templates under `Config/`:

```text
Config/config.json
Config/config_dev.json
Config/config_dev_swagger.json
Config/config_prod.json
Config/config_test.json
```

### Main configuration fields

| Field                                                                  | Purpose                                                                |
| ---------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| `authorization_lists`                                                  | endpoint classification for whitelist and resource-based authorization |
| `allowedOrigins`                                                       | exact CORS origin allowlist                                            |
| `servicelocation`                                                      | location used by version-related executable lookup                     |
| `deploymentlocation`                                                   | deployment directory used by runtime/auth helpers                      |
| `loglevel`                                                             | application log level                                                  |
| `domain`                                                               | optional cookie domain                                                 |
| `secureCookie`                                                         | adds `Secure` to cookies                                               |
| `httpOnlyCookie`                                                       | adds `HttpOnly` to cookies                                             |
| `cookieExpireSeconds`                                                  | browser/session lifetime                                               |
| `baseUrlExtension`                                                     | API mount prefix; supplied templates use `/`                           |
| `preferredidp`                                                         | optional Keycloak identity-provider hint                               |
| `oiidentitysource`                                                     | `keycloak`, `auto`, or LDAP-boundary mode                              |
| `oiallowinsecuretls`                                                   | disables OIDC certificate verification when true; development only     |
| `oiuserkeys`                                                           | semicolon-separated user-claim mapping                                 |
| `oiusergroupkeys`                                                      | claim name plus accepted groups                                        |
| `oildapconfigurationendpoint`                                          | OIDC discovery endpoint for the LDAP/ADFS boundary                     |
| `oikeycloakbase` / `oirealm`                                           | Keycloak location and realm                                            |
| `oiclientid` / `oiclientsecret`                                        | confidential client credentials; inject securely                       |
| `oiredirectendpoint`                                                   | exact OIDC callback URL                                                |
| `oiuserinfo` / `oilogoutendpoint` / `oiauthendpoint` / token endpoints | OIDC endpoint templates                                                |
| `loginurl` / `redirectafterlogin`                                      | frontend/login navigation targets                                      |
| `systemuser`                                                           | configured administrative/system identity                              |

The legacy `function_modules` key is no longer part of active plugin dispatch. REST ownership is resolved exclusively from plugin endpoint contracts.

### MolgenDB configuration

The staged MolgenDB plugin expects:

```text
deployment/<debug-or-release>/plugins/database/MolgenDB/
├── libMolgenDB.<ext>
├── config.json
└── database.ini
```

`config.json` defines technical MSSQL settings such as server, port, TLS/auth mode, pool size, and the placeholder INI file. `database.ini` supplies environment-specific placeholder values.

Keep both database files outside source control when they contain credentials.

## Build and deployment

### Prerequisites

At minimum, a build host needs:

- Rust/Cargo with Rust 2024 edition support
- a native linker and standard C/C++ build tools required by dependencies
- OpenSSL build tooling required by the vendored/native dependencies
- ODBC runtime/development packages and an appropriate SQL Server driver for the real database path
- Docker only when using the supplied container workflow

The repository's shell staging workflow is primarily Unix-oriented. Linux uses `so` for dynamic libraries; macOS uses `dylib`. The current scripts do not provide a complete Windows staging workflow.

### Environment variables used by the build scripts

```bash
export EZFBACKEND_HOME="$PWD"
export EZFBACKEND_SHAREDLIBS=so       # dylib on macOS
export EZFBACKEND_SWAGGERUI=1
export EZFBACKEND_LOGIN_REQUIRED=1
```

### Build

Debug + release staging:

```bash
./run_make_dev.sh
```

Release staging:

```bash
./run_make.sh
```

Manual Cargo builds:

```bash
cargo build --workspace
cargo build --workspace --release
```

Manual staging is handled by `make.sh`:

```bash
./make.sh build
./make.sh build --release
```

The release script currently hard-codes `login_required`; `run_make_dev.sh` and can select `no_login_required`.

### Runtime start

The secure wrapper is the preferred entry point:

```bash
./02-ezf-backend.sh init
./02-ezf-backend.sh status
./02-ezf-backend.sh server
```

It locates the backend in this order unless `EZFBACKEND_BINARY` is set explicitly:

1. `deployment/release/run.sh`
2. `target/release/BackendSrv`
3. root-level `BackendSrv` binary

The wrapper loads the Rocket secret from a protected file and exports it only for the backend process.

### Docker

The supplied `Docker/Dockerfile` builds the service, stages the release artifacts, cleans the container layout, exposes port `8081`, and starts the image with a long-running command.

The repository also contains `Docker/Create_docker_image.sh` for GHCR tagging/pushing.

The checked-in GitHub Actions workflows currently reference `Docker/dockerfile_dev` and `Docker/dockerfile_prod`, while those files are **not present in the supplied archive**. Treat those workflows as repository consistency items that need to be reconciled before using them as CI/CD gates.

## Administrative CLI

`BackendSrv` supports protected operational commands through `02-ezf-backend.sh`:

```bash
./02-ezf-backend.sh connect
./02-ezf-backend.sh sysuser
./02-ezf-backend.sh import patient.json process.json
./02-ezf-backend.sh import --dir ./import-data
./02-ezf-backend.sh import --template ./process-template.json
./02-ezf-backend.sh export ./export
./02-ezf-backend.sh export --template ./template-export
./02-ezf-backend.sh raw --plugins-catalog
```

Direct command-line options include:

```text
--connect
--sysuser
--import <directory-or-file-list>
--export <directory>
--template
--dir
--swagger
--plugins-catalog
```

Operational commands require the configured Rocket secret. The wrapper supports a protected secret file and rejects interactive secret input when appropriate.

## Caching and runtime limits

### VariantFilter SNV cache

Default policy:

| Limit                     |   Default |
| ------------------------- | --------: |
| Idle TTL                  |  `30 min` |
| Maximum sessions          |      `16` |
| Estimated resident memory | `256 MiB` |

Environment overrides use:

```text
VARIANT_FILTER_SNV_CACHE_TTL_SECS
VARIANT_FILTER_SNV_CACHE_MAX_SESSIONS
VARIANT_FILTER_SNV_CACHE_MAX_BYTES
```

The cache uses least-recently-used eviction among inactive sessions. An active load is never evicted, and newer load generations supersede stale in-flight publications.

### VariantFilter filtered-result cache

Default policy:

| Limit                     |   Default |
| ------------------------- | --------: |
| Idle TTL                  |  `10 min` |
| Maximum sessions          |      `16` |
| Estimated resident memory | `128 MiB` |

Environment overrides use:

```text
VARIANT_FILTER_FILTERED_CACHE_TTL_SECS
VARIANT_FILTER_FILTERED_CACHE_MAX_SESSIONS
VARIANT_FILTER_FILTERED_CACHE_MAX_BYTES
```

### Plugin runtime limits

| Variable                          | Default | Meaning                                                                                           |
| --------------------------------- | ------: | ------------------------------------------------------------------------------------------------- |
| `EZF_PLUGIN_CALL_TIMEOUT_MS`      | `30000` | caller-visible plugin call timeout                                                                |
| `EZF_PLUGIN_UNLOAD_TIMEOUT_MS`    | `10000` | wait for in-flight calls to quiesce                                                               |
| `EZF_PLUGIN_LIFECYCLE_TIMEOUT_MS` | `10000` | timeout for `on_unload` / `destroy` callbacks                                                     |
| `EZF_PLUGIN_WORKER_THREADS`       |    `16` | host-side runtime workers per plugin; does not increase child-process parallelism in process mode |
| `EZF_PLUGIN_MAX_CONCURRENT_CALLS` |    `32` | maximum admitted calls per plugin, including calls waiting for execution                          |

Timeouts are bounded by the runtime implementation; plugin cancellation remains cooperative.

## Testing

The repository contains unit tests across the workspace plus dedicated dynamic-library integration/stress suites.

The most important PluginHost coverage includes:

- real dynamic library load/execute/unload/reload
- deterministic discovery and canonicalized paths
- required/optional load policy and rollback
- bounded persistent worker-pool execution
- concurrent plugin calls
- caller timeouts with cooperative cancellation
- unload quiescing and lifetime ordering
- `on_unload` / `destroy` retry semantics
- plugin panic isolation
- health/readiness state transitions
- database capability crossing the real ABI boundary
- cancellation propagation across the database-plugin ABI
- concurrency overload and slot release
- serialized load/unload/reload operations
- long-running P2 stress, soak, and multi-plugin stress suites

VariantFilter tests additionally cover session ownership, cache cleanup, bounded caches, concurrent load publication ordering, SNV normalization/validation, and endpoint-level migration behavior.

Useful commands in a fully provisioned Rust environment are:

```bash
cargo test --workspace
cargo test -p PluginHost --test dynamic_library_loader
cargo test -p PluginHost --test pluginhost_p2
cargo test -p VariantFilter
```

### Minimal standalone plugin test host

`PluginTestHost` provides the `ezf-plugin-test-host` CLI. It loads one exact dynamic-library path in an independent `PluginHostInstance`, validates ABI V2 and the manifest, lists endpoints, executes a JSON request, and unloads the plugin without starting `BackendSrv`. It uses the In-Process executor and a deterministic database mock (empty query results, one affected row for execute operations).

```bash
cargo run -p PluginTestHost -- inspect ./path/to/libdomain_plugin.so
cargo run -p PluginTestHost -- call ./path/to/libdomain_plugin.so --request PluginTestHost/examples/request.json
```

See [`PluginTestHost/README.md`](PluginTestHost/README.md) for the request-file schema and mock behavior. This mock does not validate real SQL behavior; live database integration requires a disposable, non-production SQL Server environment with matching schema.

### Selenium/component UI tests without Keycloak

The opt-in Cargo feature `component-test-auth` adds a debug-build-only test-session endpoint. It
issues only the opaque `sid_token` cookie and lets Selenium tests call `/isAuthenticated`,
`/pluginCatalog`, and the normal plugin routes without requiring an active Keycloak/LDAP service.
The test runner must keep `EZF_COMPONENT_TEST_API_KEY` out of browser JavaScript. Setup details,
network restrictions, session expiry, and the separate OIDC integration-test scope are documented in
[`docs/COMPONENT_TEST_AUTH.md`](docs/COMPONENT_TEST_AUTH.md).

## Operational notes and known limitations

### Current repository consistency items

1. The supplied archive contains credential material in multiple places. Rotate and remove it before any deployment or publication.
2. The GitHub Actions workflows refer to Dockerfiles that are absent from the supplied archive.
3. `deployment/` in the archive contains staged API libraries, but a clean environment should regenerate the deployment tree from the source configuration rather than trusting archived runtime files.
4. The shell build system is Unix-oriented and manipulates Cargo manifests in-place.
5. Release builds currently force `login_required`; configurable login selection is only implemented in the development build script.

### Plugin architecture considerations

- Plugins must be compiled against the compatible ABI V2 contract and logical manifest contract version.
- ABI layout changes require a new ABI version and constructor symbol rather than silently reusing `InstantiateV2`.
- Plugin callbacks must cooperate with cancellation. The host cannot safely abort arbitrary plugin code.
- Data-source selection is capability/manifest based. Application plugins should not hard-code a concrete database implementation when the neutral `DatabaseContracts` path is available.
- Legacy ProcessTracker function/protocol compatibility has been removed; endpoint contracts are the only REST dispatch model.

### Logging

Logging is configured by `Infrastructure` during application startup and consumed directly through the process-wide `log` facade. Database and plugin-related operations remain instrumented in the source; production deployments should keep the log level and log destination aligned with operational and privacy requirements.

## Project structure

```text
EZF-Backend/
├── BackendSrv/                 # executable and CLI
├── UserApi/                    # Rocket, auth guards, sessions, static/dynamic REST API
├── UseCases/                   # application services and ports
├── Infrastructure/             # composition root and concrete adapters
├── ApplicationConfig/          # application/runtime configuration contracts
├── DatabaseContracts/          # neutral DB request/response contract
├── PluginAbi/                  # C-compatible ABI V2
├── PluginContracts/            # plugin SDK, catalog, endpoint contract
├── PluginHost/                 # dynamic loader + bounded runtime
├── PluginTestHost/             # standalone CLI for testing one plugin without BackendSrv
├── Plugins/
│   ├── ProcessTracker/         # process/form/view/dataset domain plugin
│   ├── VariantFilter/          # SNV load/cache/filter domain plugin
│   └── Database/MolgenDB/      # MSSQL data-source plugin
├── Config/                     # environment templates
├── Docker/                     # container tooling
├── Queries/                    # SQL utilities
├── TestData/                   # test data
├── docs/                       # detailed architecture documentation
├── odbc-rs/                    # local ODBC component
├── welds*/                    # local ORM components
├── run_make.sh
├── run_make_dev.sh
├── set_enviro.sh
└── 02-ezf-backend.sh
```

## Further documentation

- [Domain Plugin Cookbook](docs/DOMAIN_PLUGIN_COOKBOOK.md)
- [Domain Plugin Cookbook (German)](docs/DOMAIN_PLUGIN_COOKBOOK_DE.md)

- [REST API architecture](docs/REST_API_ARCHITECTURE.md)
- [REST API architecture (German)](docs/REST_API_ARCHITECTURE_DE.md)
- [Database plugin architecture](docs/DATABASE_PLUGIN_ARCHITECTURE.md)
- [Database plugin architecture (German)](docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
- [PatientMaster domain ownership](docs/PATIENT_MASTER_OWNERSHIP.md)
- [PatientMaster domain ownership (German)](docs/PATIENT_MASTER_OWNERSHIP_DE.md)
- [ProcessTracker plugin](Plugins/ProcessTracker/README.md)
- [ProcessTracker plugin (German)](Plugins/ProcessTracker/README_DE.md)
- [VariantFilter plugin](Plugins/VariantFilter/README.md)
- [VariantFilter plugin (German)](Plugins/VariantFilter/README_DE.md)
- [MolgenDB plugin](Plugins/Database/MolgenDB/README.md)
- [MolgenDB plugin (German)](Plugins/Database/MolgenDB/README_DE.md)

## License

`EZF-Backend` is licensed under **MIT OR Apache-2.0** as declared by the workspace manifests.
