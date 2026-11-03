# ProcessTracker plugin

| Property | Current source value |
|---|---|
| Cargo package | `ProcessTracker` |
| Package version | `2.0.1` |
| Plugin kind | `Domain` |
| Library type | `cdylib` |
| ABI | Plugin ABI V2 (`2`) |
| Manifest contract | version `8` |
| Manifest endpoints | 13 (12 are currently in the API startup-required route list) |

`ProcessTracker` owns the process/form domain capability: process templates, patient process instances, form trees and fields, process-oriented patient views, dataset import/export, and form persistence. It is a Domain plugin, not a Rocket service and not a database-driver plugin.

## Responsibility boundary

- The plugin owns the process/form endpoint contract, endpoint validation and request-to-use-case mapping.
- `Application` contains use-case functions and source traits (ports).
- `Entities` contains process, form, field, extension and view models.
- `Adapters` implements the persistence/query ports using plugin-local SQL assets and `DatabaseContracts`.
- `PluginHost` owns dynamic loading, endpoint routing, execution admission and lifecycle.
- `UserApi` owns HTTP transport and the authenticated `PluginPrincipal` placed in `PluginEndpointRequest`.
- The selected `DataSource` plugin (currently `MolgenDB`) owns MSSQL connectivity. ProcessTracker does not construct an MSSQL client and does not link to the MolgenDB crate.

## Request and data-flow diagram

```mermaid
flowchart TD
  HTTP[HTTP request] --> UA["UserApi<br/>route from manifest + AuthorizeToken"]
  UA --> HOST["PluginHostInstance<br/>endpoint index and executor"]
  HOST --> PTLIB["ProcessTracker cdylib<br/>IPlugin::handle_endpoint"]
  PTLIB --> API["Api<br/>manifest, parsing, validation, response mapping"]
  API --> APP["Application<br/>use case + source trait"]
  APP --> AD["Adapters<br/>Molgen-named read/write adapters"]
  AD --> SQL["Embedded SQL assets<br/>RustEmbed"]
  AD --> DC["DatabaseContracts<br/>Query / Execute"]
  DC --> DBHOST[PluginHost DataSource capability]
  DBHOST --> MDB[MolgenDB DataSource]
  MDB --> MSSQL[(Microsoft SQL Server)]
```

The adapters' `Molgen*` names describe the current SQL/data-source implementation. Their boundary to the host is still the neutral `DatabaseContracts` request/response model. Changing the DataSource implementation should not require ProcessTracker to depend on that implementation's Rust types.

## Public endpoint manifest

The manifest is built in `src/Api/mod.rs` by `manifest()` and consumed by `PluginHost`/`UserApi` to generate the actual Rocket routes and OpenAPI entries.

| Method | Path | Contract summary |
|---|---|---|
| GET | `/getTreeByProcessId` | Reads a recursive process tree by process definition ID. `pid=<process UUID>` is required; optional `template=true/false` defaults to `false`. When `template=true`, every `process_value_id` property is removed recursively from the response. |
| GET | `/getProcessListById` | Lists process templates or patient processes. `template` is required; `pid` is required when `template=false`, while `includeInactives` is used for template lists. |
| GET | `/getProcessById` | Reads one process template or process instance. `template` and `pid` are required; `includeInactives` applies to template reads. |
| GET | `/getFormById` | Reads one template or process form. `template`, `pid` and `fid` are required; `includeInactives` applies to template reads. |
| GET | `/getRecursiveFormById` | Reads recursive child forms. Requires `pid`, `fid` and `pfvid`; `cfvid` is optional. |
| GET | `/getFieldExtension` | Reads dynamic field-extension values. Query fields include `formid`, `fieldid`, `optionnames` and optional `formvalueid`. |
| GET | `/getViewByProcessIdRowCount` | Counts rows in the process-oriented view. Query fields include `table`, `pid` and optional Base64-encoded filter JSON. |
| GET | `/getViewByProcessId` | Reads the process-oriented patient view. Query fields include `table`, `pid` and optional Base64-encoded filter JSON. |
| POST | `/persistProcessTemplate` | Deserializes a JSON array of process templates and persists it. Success is `204 No Content`. |
| POST | `/persistProcessForm` | Deserializes process/patient identifiers and a form payload, then persists it. Success is `204 No Content`. |
| POST | `/persistRecursiveProcessForm` | Deserializes process/patient identifiers and a recursive child form, then persists it. Success is `204 No Content`. |
| POST | `/exportDataset` | Exports a process dataset; handler query fields are `path` and optional `template`. |
| POST | `/importDataset` | Imports Base64-encoded JSON dataset data; handler query fields are `data` and optional `template`. |

For the manifest helper `get(...)`, the business query is exposed as the required multiline query parameter named `query` (except `getTreeByProcessId`, which declares `pid` and the optional `template` flag directly). The handler unwraps/decodes the query value and parses the fields shown above. Handlers that call `business_query_lower` lowercase the entire decoded business-query string (including values) before parsing; view/filter and dataset handlers use the case-preserving `business_query` path. For `getProcessListById`, `pid` is conditional: it is required for patient-process lists (`template=false`), not for process-template lists (`template=true`).

### Startup-required versus additional route

`UserApi/src/ApiHelper/ApiStartUp.rs` currently requires these 12 ProcessTracker routes for application readiness:

- `GET /getProcessListById`
- `GET /getProcessById`
- `GET /getFormById`
- `GET /getRecursiveFormById`
- `GET /getFieldExtension`
- `GET /getViewByProcessIdRowCount`
- `GET /getViewByProcessId`
- `POST /exportDataset`
- `POST /importDataset`
- `POST /persistProcessTemplate`
- `POST /persistProcessForm`
- `POST /persistRecursiveProcessForm`

`GET /getTreeByProcessId` is a valid manifest endpoint but is not currently in that required list. The startup gate resolves route ownership by method/path in the plugin catalog rather than by checking the plugin name.

## Layer and source layout

```text
Plugins/ProcessTracker/
├── Cargo.toml
├── sql/                         # Embedded query and persistence scripts
└── src/
    ├── lib.rs                   # IPlugin, host capability capture, ABI export
    ├── Api/mod.rs               # Manifest, endpoint dispatch, parsing and response mapping
    ├── Application/             # Use cases and source traits
    ├── Entities/                # Process, form, field and view models
    ├── Adapters/
    │   ├── Reading/             # Query-side database adapters
    │   └── Writing/             # Persistence and dataset-import adapters
    └── Support/mod.rs           # Plugin-local RustEmbed SQL helper
```

The application modules are split by use case: `process_tree`, `process_templates`, `patient_processes`, `form_lists`, `form_fields`, `recursive_form_fields`, `field_extensions`, `process_view`, `view_row_count`, `dataset_export`, `dataset_import`, `persist_process_template`, `persist_process_form` and `persist_recursive_process_form`.

Read adapters include process-tree, form-tree, process-view, view-row, field and form-field operations. Write adapters cover dataset import, process-template persistence, form persistence and recursive-form persistence. SQL is embedded from `sql/` through `rust-embed`, so the plugin does not need to read source SQL files at runtime.

## Database access

At `IPlugin::on_load_with_host`, ProcessTracker stores the optional `PluginDatabaseCapability` from `PluginHostServices`. Endpoint execution is wrapped in `PluginContracts::ApiContract::with_database_executor`. Adapters build `DatabaseRequest::Query` or `DatabaseRequest::Execute` values and call the SDK database helpers.

No `MssqlClient`, Welds type, Tiberius type or concrete MolgenDB symbol crosses the plugin boundary. The host resolves the single loaded `DataSource` plugin and forwards the neutral request. A missing/ambiguous DataSource becomes an explicit database capability error.
Read-oriented handlers pass `request.principal.user_id` into their use cases. Dataset export/import and the process/form persistence handlers use `request.principal.username` for their write-side attribution. Authentication itself remains the responsibility of `UserApi` and its request guard.

## Build and tests

Run from the repository root:

```bash
cargo build -p ProcessTracker --locked
cargo test -p ProcessTracker --locked
```

The package builds a platform-specific dynamic library (`cdylib`). The repository build scripts place it directly under `deployment/{debug|release}/plugins/` alongside the other Domain plugins.

For an isolated test without starting `BackendSrv`, build the test host and worker and use the resulting library:

```bash
cargo build -p PluginTestHost -p PluginWorker --locked
cargo run -p PluginTestHost -- inspect ./target/debug/libProcessTracker.so
```

Use the platform-specific library suffix (`.so`, `.dylib` or `.dll`). Scenario and live database options are documented in [`../../PluginTestHost/README.md`](../../PluginTestHost/README.md).

## Contract details to keep aligned

- The current plugin package version is `2.0.1`; the logical manifest contract is SDK contract version `8`; the binary ABI remains version `2`.
- `POST /exportDataset` and `POST /importDataset` are created with the shared SDK `post()` helper, which declares `application/json` and the shared JSON body limit. Their current handlers, however, parse `path`/`data` from the `query` parameter and do not deserialize `request.body`. Keep this descriptor/handler mismatch visible until it is deliberately resolved in source.
- The `GET /getTreeByProcessId` route is in the plugin manifest but not in the current startup-required endpoint list.
- ProcessTracker is the fachliche Eigentümer of process/form tracking behavior; it consumes patient identity through identifiers/principal data but does not become the owner of patient master data.
