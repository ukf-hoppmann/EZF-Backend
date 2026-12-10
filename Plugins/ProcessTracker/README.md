# ProcessTracker plugin

| Property           | Current source value                     |
| ------------------ | ---------------------------------------- |
| Cargo package      | `ProcessTracker`                         |
| Package version    | `2.1.3`                                  |
| Plugin kind        | `Domain`                                 |
| Library type       | `cdylib`                                 |
| ABI                | Plugin ABI V2 (`2`)                      |
| Manifest contract  | version `12`                             |
| Manifest endpoints | 15 (registered from the plugin manifest) |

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

The manifest is built in `src/Api/manifest.rs` by `manifest()` and consumed by `PluginHost`/`UserApi` to generate the actual Rocket routes and OpenAPI entries.

| Method | Path                           | Contract summary                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------ | ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| GET    | `/getTreeByProcessId`          | Returns one recursive process-template JSON object by process-definition UUID (`pid`), with `current_step`, process/form/field activation flags, form and field ordering, field types, `field_options`, `enum_options` (including option IDs, labels, positions and activation flags), and nested child-form definitions. Every field includes its `field_type`, including `FORM` fields; the relationship is additionally represented by `child_form_id` and `child_forms`. `child_formvalue_label` options include the option-definition `active` flag as well as the child-field ID list under `value.active`. Patient-specific `form_value_id` and `parent_form_value_id` keys are omitted entirely. Optional `includeInactives` (default `false`) includes the latest process, form, field and relationship definitions even when inactive. |
| GET    | `/getTreeByProcessValueId`     | Returns one JSON object for exactly one process instance identified by process-value UUID (`pid`), with `process_value_id`, `process_name`, `current_step` and root forms (`form_id`, `form_label`, `form_position`, `form_value_id`). A form includes `form_fields` only when it has at least one instantiated child form; those child forms are nested under the corresponding field and recursively follow the same rule. Child forms expose their own `form_value_id` and direct `parent_form_value_id`; root forms omit the parent key. Forms without child instances stay flat. `process_id`, `form_name` and `field_name` are not part of this response.                                                                                                                                                                                  |
| GET    | `/getProcessListById`          | Lists process templates or patient processes. `template` is required; `pid` is required when `template=false`; optional `includeInactives` applies to template lists.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| GET    | `/getProcessById`              | Reads one process template or process instance. `template` and `pid` are required; `includeInactives` applies to template reads.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| GET    | `/getFormById`                 | Reads one template or process form. `template`, `pid` and `fid` are required; optional `includeInactives` applies to template reads.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| GET    | `/getRecursiveFormById`        | Reads recursive child forms for the process-value UUID `pid`. Requires `pid`, `fid` and `pfvid`; optional `cfvid` narrows the child form value.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| GET    | `/getFieldExtension`           | Reads dynamic field-extension values. Query fields include `formid`, `fieldid`, `optionnames` and optional `formvalueid`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| GET    | `/getViewByProcessIdRowCount`  | Counts rows in the process-oriented view. Query fields include `table`, `pid`, optional Base64-encoded filter JSON and `includeInactives` (defaults to `false`).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| GET    | `/getViewByProcessId`          | Reads the process-oriented patient view. Query fields include `table`, `pid`, optional Base64-encoded filter JSON and `includeInactives` (defaults to `false`). Every result row includes `process_value_id` and `active`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| POST   | `/persistProcessTemplate`      | Deserializes a JSON array of process templates and persists it. Success is `204 No Content`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| POST   | `/persistProcessForm`          | Deserializes process/patient identifiers and a form payload, then persists it. Success is `204 No Content`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| POST   | `/persistRecursiveProcessForm` | Deserializes process/patient identifiers and a recursive child form, then persists it. Success is `204 No Content`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| POST   | `/setProcessValueActiveState`  | Activates or deactivates one `process_values` record. Request: `process_value_id` and `active`; reactivation selects the newest inactive record in the process/patient scope resolved internally from the supplied ID. The response contains the ID actually activated.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| GET    | `/exportDataset`               | Exports process datasets; `path` is required, optional `template` defaults to `false`, and optional `contractVersion` defaults to `1`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| POST   | `/importDataset`               | Imports Base64-encoded JSON dataset data; `data` is required, optional `template` defaults to `false`, and optional `contractVersion` defaults to `1`. The payload is supplied as query parameters, not a JSON request body.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |

The manifest exposes the business fields as direct URL query parameters, matching the handler behavior. The two tree endpoints also use direct query parameters (`pid`, and optional `includeInactives` for the process-definition tree). `getProcessListById` requires `pid` only for patient-process lists (`template=false`); it is omitted for template lists. For backwards compatibility, handlers that previously accepted `query=<encoded business query>` continue to accept legacy wrappers, including historical outer parameter names and an additional URL-encoding layer. Query values retain their original case (notably file-system paths and field option names); parameter names are matched case-insensitively. `importDataset` is query-based and does not consume a request body. Both dataset endpoints use the application-level `ProcessDatasetContracts::DatasetTransferContract` version `1`. Backend-generated calls send `contractVersion=1`; legacy callers may omit the parameter and are interpreted as version 1. Invalid or unsupported versions are rejected with HTTP 400. Successful responses remain numeric JSON values (the imported-row count or exported-file count).

`field_options` may additionally contain an `attributes` array of objects with `id`, `active` and `option_attribute`. The array is populated automatically from `field_option_attributes` when rows exist for the shared option definition; when no rows exist, the `attributes` property is omitted. Reads include active and inactive attribute rows so the UI can display and change their state. The same projection is used by form reads, process-tree reads and dataset exports. On definition persistence, an omitted or `null` property leaves existing attributes unchanged, while an explicit empty array clears them; a non-empty array replaces the option's attribute set. Provided IDs and activation flags are retained; missing IDs are generated and a missing `active` value defaults to `true`. Attributes belong to the shared option definition, not to an individual field link. String-array inputs are not supported; every attribute must be supplied as an object.

### Application startup readiness

Application startup does not maintain a fixed list of required ProcessTracker routes. `UserApi` evaluates the active Domain API snapshot provided by `PluginHostInstance`: it reports the active endpoint registrations, detects missing route registrations, and checks the health of the plugins that own those endpoints. Startup API readiness requires a non-empty snapshot, no missing route registrations and healthy owners for the active Domain API set.

The 15 routes in the ProcessTracker manifest are therefore not duplicated in a separate ProcessTracker-specific startup-required list. Both tree endpoints are registered independently and participate in readiness as part of the active Domain API snapshot.

Both view endpoints use the same selection rule: by default (`includeInactives=false`), only active `process_values` belonging to the requested process definition are considered. With `includeInactives=true`, **all** active and inactive `process_values` belonging to that process definition are considered, including multiple inactive values for the same patient. No inactive row is reduced to a “latest” record. `process_value_id` uniquely identifies the view row; `active` reports the state of that process-value instance. The row-count query uses exactly the same active/inactive selection rule as the view query.

## Layer and source layout

```text
Plugins/ProcessTracker/
├── Cargo.toml
├── sql/                         # Embedded query and persistence scripts
└── src/
    ├── lib.rs                   # IPlugin, host capability capture, ABI export
    ├── Api/
    │   ├── mod.rs               # API entry point and stable endpoint-ID dispatch
    │   ├── common.rs            # Shared query parsing, validation and response helpers
    │   ├── manifest.rs          # Plugin manifest and published request examples
    │   ├── handlers/            # Endpoint handlers grouped by responsibility
    │   │   ├── trees.rs
    │   │   ├── processes.rs
    │   │   ├── forms.rs
    │   │   ├── views.rs
    │   │   ├── datasets.rs
    │   │   └── persistence.rs
    │   └── tests.rs             # API contract and behavior tests
    ├── Application/             # Use cases and source traits
    ├── Entities/                # Process, form, field and view models
    ├── Adapters/
    │   ├── Reading/             # Query-side database adapters
    │   └── Writing/             # Persistence and dataset-import adapters
    └── Support/mod.rs           # Plugin-local RustEmbed SQL helper
```

The application modules are split by use case: `process_tree`, `process_templates`, `patient_processes`, `form_lists`, `form_fields`, `recursive_form_fields`, `field_extensions`, `process_view`, `view_row_count`, `dataset_export`, `dataset_import`, `persist_process_template`, `persist_process_form`, `persist_recursive_process_form` and `set_process_value_active_state`.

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
cargo build --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost -p PluginWorker --locked
cargo run --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost -- inspect ./target/debug/libProcessTracker.so
```

Use the platform-specific library suffix (`.so`, `.dylib` or `.dll`). Scenario and live database options are documented in [`../../Plugin-Platform/PluginTestHost/README.md`](../../Plugin-Platform/PluginTestHost/README.md).

## Contract details to keep aligned

- The current plugin package version is `2.0.4`; the logical manifest contract is SDK contract version `12`; the binary ABI remains version `2`.
- `GET /exportDataset` declares required `path` and optional `template` and `contractVersion`. `POST /importDataset` declares required `data` and optional `template` and `contractVersion`; it does not consume or deserialize a request body. Both use the application-level `ProcessDatasetContracts::DatasetTransferContract` version `1`.
- `GET /getTreeByProcessId` and `GET /getTreeByProcessValueId` are separate manifest routes. Readiness is evaluated through the active Domain API snapshot, not through a hard-coded ProcessTracker route list.
- ProcessTracker is the fachliche Eigentümer of process/form tracking behavior; it consumes patient identity through identifiers/principal data but does not become the owner of patient master data.
