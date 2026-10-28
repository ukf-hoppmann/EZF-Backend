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

| Use case | Input | Output | Side effect |
| --- | --- | --- | --- |
| `get_case_summary` | `case_id` | `CaseSummary` | none |
| `create_case_note` | `case_id`, note text | `CaseNote` | database write |

At this stage answer four questions:

1. What is the business operation?
2. What input is required and what is optional?
3. What invariants must always hold?
4. Which external dependencies are needed?

The answers become the Application and Domain layers. The REST API is only one delivery mechanism for those use cases.

### Step 2 — Define the REST API contract

Define the API before writing the implementation.

For this example:

| Method | Path | Endpoint ID | Request | Response |
| --- | --- | --- | --- | --- |
| GET | `/getCaseSummary` | `get-case-summary` | query `caseId` | JSON `CaseSummary` |
| POST | `/createCaseNote` | `create-case-note` | JSON body | JSON `CaseNote` |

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

| HTTP status | Meaning |
| ---: | --- |
| `400` | malformed or invalid input |
| `401` | unauthenticated; normally handled by `UserApi` |
| `403` | unauthorized; normally handled by `UserApi`/UMA |
| `404` | requested domain object does not exist |
| `409` | business conflict, when applicable |
| `500` | unexpected plugin/server failure |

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

For example, the current API startup requires specific REST endpoint contracts used by the built-in application flows. The providing plugin is resolved from the manifest catalog, so application code does not depend on a concrete plugin name. A new independent capability can remain optional during initial rollout.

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

**Mistake: removing legacy protocol functions just because the new endpoint works.** In the current migration strategy, compatibility paths may remain until their final consumers are migrated.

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
