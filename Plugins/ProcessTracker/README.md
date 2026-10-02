# ProcessTracker plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../README.md) · [Database plugin architecture](../../docs/DATABASE_PLUGIN_ARCHITECTURE.md)

`ProcessTracker` is the process/form/view/dataset domain plugin. Its current public API is manifest-driven and framework-neutral; Rocket routes and authentication remain in `UserApi`.

## Status

| Property | Current value |
| --- | --- |
| Package | `ProcessTracker` |
| Package version | `2.0.0` |
| Plugin kind | `Domain` |
| Library type | Rust `cdylib` |
| Runtime name | `ProcessTracker` |
| Plugin-specific config | none |
| Current database target | `MolgenDB` |
| Logical contract | `6` |
| Stable ABI | V2 / `InstantiateV2` |

## Public endpoints

| Method | Path | Endpoint ID | Purpose |
| --- | --- | --- |
| GET | `/getProcessListById` | `get-process-list-by-id` | process templates or patient processes |
| GET | `/getProcessById` | `get-process-by-id` | one process template or process instance |
| GET | `/getFormById` | `get-form-by-id` | one template or process form |
| GET | `/getRecursiveFormById` | `get-recursive-form-by-id` | recursive child forms |
| GET | `/getFieldExtension` | `get-field-extension` | dynamic field-extension values |
| GET | `/getViewByProcessIdRowCount` | `get-view-row-count` | row count for a process view |
| GET | `/getViewByProcessId` | `get-view` | process-oriented patient view |
| POST | `/persistProcessTemplate` | `persist-process-template` | persist a process template |
| POST | `/persistProcessForm` | `persist-process-form` | persist a process form |
| POST | `/persistRecursiveProcessForm` | `persist-recursive-process-form` | persist recursive form data |
| POST | `/exportDataset` | `export-dataset` | export process dataset files |
| POST | `/importDataset` | `import-dataset` | import process dataset content |

Endpoint query/body descriptors are exported through the plugin manifest and incorporated into the combined OpenAPI document by `UserApi`.

## Plugin functions and compatibility

The manifest still exposes logical function ownership for compatibility consumers:

```text
GetTemplateProcessList
GetFormListByProcessId
GetFormFieldsByFormId
GetRecursiveFormFieldsByFormId
GetFieldExtension
GetProcessListByPatientId
GetViewByProcessIdRowCount
GetViewByProcessId
DatasetExporter
PersistProcessForm
PersistRecursiveProcessForm
ProcessTemplateImporter
DatasetImporter
```

These names remain because older function-based consumers have not all been removed yet. **The legacy compatibility path stays in place for now.**

The REST paths listed above are already routed through local ProcessTracker application services for the migrated reads/views/export flow. Further cleanup is intentionally deferred.

## Architecture

```mermaid
flowchart LR
    API[UserApi] --> PT[ProcessTracker]
    PT --> App[ProcessTracker Application services]
    App --> Adapter[ProcessTracker database adapters]
    Adapter --> Contracts[DatabaseContracts]
    Contracts --> Host[PluginHost]
    Host --> MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
```

The plugin does not depend on Rocket. It receives an already-authenticated `PluginEndpointRequest` and a sanitized `PluginPrincipal` from the host layer.

## Database boundary

The migrated adapters in `src/Adapters/Reading` and `src/Adapters/Writing` own ProcessTracker-specific SQL and mapping. They request only the columns they need through `DatabaseContracts` and invoke `IPlugin::execute_database`.

The database plugin sees only neutral database requests. ProcessTracker domain DTOs and SQL-to-domain mapping remain on the ProcessTracker side.

The migration deliberately preserves response compatibility where necessary. For example, recursive-form application logic can still reproduce the legacy one-element-list response shape.

## Remaining legacy path

Legacy function/protocol dispatch has **not** been removed. It remains available for older internal callers while the migration progresses operation by operation.

The intended cleanup rule is:

```text
migrate REST/application flow
        -> verify parity
        -> migrate remaining internal callers
        -> remove compatibility consumer
        -> remove legacy dispatch
```

This keeps the current deployment functional while the architectural boundary is tightened incrementally.

## Runtime layout

ProcessTracker itself has no plugin-specific runtime configuration file. The staged layout is:

```text
deployment/<debug-or-release>/plugins/
├── libProcessTracker.<ext>
└── database/
    └── MolgenDB/
        ├── libMolgenDB.<ext>
        ├── config.json
        └── database.ini
```

## Build

```bash
cargo build -p ProcessTracker
cargo build -p ProcessTracker --release
```

When using the repository staging scripts:

```bash
./run_make_dev.sh
./run_make.sh
```

The scripts copy the plugin library into the matching deployment profile.

## Testing

The current plugin tests cover the migrated application services, result mapping, typed database parameters, expected result shapes, and migration-specific behavior.

Useful commands:

```bash
cargo test -p ProcessTracker
cargo check -p ProcessTracker --all-targets
```

Real database execution requires a non-production SQL Server integration environment.

## Safety and runtime notes

- Authentication and authorization are host responsibilities; the plugin never receives Keycloak secrets or the raw browser session cookie.
- Plugin calls cross the ABI boundary through serialized C-compatible payloads and are subject to host timeout/concurrency controls.
- `on_unload` is called only after PluginHost has quiesced active calls.
- Database capability selection is manifest/capability based, but the current ProcessTracker adapters are explicitly built for the `MolgenDB` data source.
- Legacy function/protocol compatibility is intentionally still present.

## Source structure

```text
Plugins/ProcessTracker/
├── Cargo.toml
├── build.rs
├── README.md
├── README_DE.md
├── sql/
└── src/
    ├── Api/            # manifest + endpoint dispatch
    ├── Adapters/       # database-specific ProcessTracker mapping
    ├── Application/    # local application services / ports
    ├── Support/
    └── lib.rs          # plugin entry point
```
