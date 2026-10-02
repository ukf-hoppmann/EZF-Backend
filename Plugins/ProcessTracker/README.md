# ProcessTracker plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../README.md)

`ProcessTracker` is the primary domain-routing plugin in the checked-in deployment configuration. It converts configured function names into internal `Protocol` objects and delegates database-backed requests to the `MolgenDB` plugin.

## Status

| Property                           | Value                                                                              |
| ---------------------------------- | ---------------------------------------------------------------------------------- |
| Cargo package                      | `ProcessTracker`                                                                   |
| Package version                    | `1.0.2`                                                                            |
| Plugin kind                        | domain/orchestration plugin                                                        |
| Library type                       | Rust `cdylib`                                                                      |
| Runtime name                       | `ProcessTracker`                                                                   |
| Plugin-specific configuration file | none                                                                               |
| Current mapping                    | all process/form/view/import/export entries in every checked-in main configuration |
| Database selected by its builders  | `MolgenDB`                                                                         |

## Architecture

```mermaid
sequenceDiagram
    autonumber
    participant API as UserApi / ApiCalls
    participant PM as PluginManager
    participant PT as ProcessTracker clone
    participant MDB as MolgenDB plugin
    participant DB as Microsoft SQL Server

    API->>PM: apply_plugin(function, params)
    PM->>PT: buildProtocol(function, params)
    PT->>PT: build MolgenDB|original-params protocol
    PT->>PM: resolve/load MolgenDB
    PM->>MDB: domainSetup(stripped protocol)
    PT->>MDB: apply(user)
    MDB->>DB: load or save
    DB-->>MDB: rows / transaction result
    MDB-->>PT: repository response
    PT-->>API: IResponse
```

For every plugin-specific builder in the current source, `KindOfDataAccessType` is `DATABASE`. The builder prefixes the original parameter string with `MolgenDB|`. `domainSetup()` splits once at `|`, uses the first part as the database-plugin name, removes the prefix, and forwards the remaining protocol to the database plugin.

### Relation to the neutral database architecture

This remains the active legacy path for all use cases except the two process-list reads, the
process/form-list read, both form-field reads, the field-extension read, both process-view
reads, and dataset export. `/getProcessListById`, `/getProcessById`, `/getFormById`,
`/getRecursiveFormById`, `/getFieldExtension`, `/getViewByProcessIdRowCount`,
`/getViewByProcessId`, and `/exportDataset` now call
ProcessTracker-local application services and Molgen adapters. Those adapters own the corresponding SQL assets,
requests typed columns through `DatabaseContracts`, and invokes `IPlugin::execute_database`.
Patient, process, and process-value IDs are validated and transported as `Uuid`. Every other use
case still depends on global `KindOfUserFunction`, repository selection, and MolgenDB's
domain-oriented transformations.

The dataset-export adapter reconstructs the legacy export tree in ProcessTracker, including recursive
ChildForms, concrete FormValue relationships, enum/field options, and template ID handling.

The old `PROCESSLISTTEMPLATES`, `PROCESSLISTBYPATIENTID`, `FORMLISTBYPROCESSID`,
`FORMFIELDSBYFORMID`, `RECURSIVEFORMFIELDSBYFORMID`, `FIELDEXTENSION`,
`VIEWBYPROCESSIDROWCOUNT`, `VIEWBYPROCESSID`, and `DATASETEXPORTER` Protocol dispatches remain temporarily available for function-based
compatibility calls; they are no longer used by their REST endpoints. Further migration should follow the same incremental pattern and
remove compatibility dispatch only after its final consumer is gone. See
[Domain-neutral database plugin architecture](../../docs/DATABASE_PLUGIN_ARCHITECTURE.md).

Unknown function names fall back to `GeneralFunctionFactory`, which may create database or file protocols for shared operations.

## Supported protocol functions

| Configured function              | Internal user function          | Repository     | Operation | Database   |
| -------------------------------- | ------------------------------- | -------------- | --------- | ---------- |
| `GetTemplateProcessList`         | `PROCESSLISTTEMPLATES`          | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetFormListByProcessId`         | `FORMLISTBYPROCESSID`           | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetFormFieldsByFormId`          | `FORMFIELDSBYFORMID`            | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetRecursiveFormFieldsByFormId` | `RECURSIVEFORMFIELDSBYFORMID`   | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetFieldExtension`              | `FIELDEXTENSION`                | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetProcessListByPatientId`      | `PROCESSLISTBYPATIENTID`        | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetViewByProcessIdRowCount`     | `VIEWBYPROCESSIDROWCOUNT`       | `RESULTREPO`   | Load      | `MolgenDB` |
| `GetViewByProcessId`             | `VIEWBYPROCESSID`               | `COREDATAREPO` | Load      | `MolgenDB` |
| `DatasetExporter`                | `DATASETEXPORTER`               | `RESULTREPO`   | Load      | `MolgenDB` |
| `PersistProcessForm`             | `FORMBYPATIENTID`               | `PERSISTREPO`  | Save      | `MolgenDB` |
| `PersistRecursiveProcessForm`    | `RECURSIVEFORMBYPATIENTID`      | `PERSISTREPO`  | Save      | `MolgenDB` |
| `ProcessTemplateImporter`        | `PROCSSTEMPLATEIMPORTER`        | `RESULTREPO`   | Save      | `MolgenDB` |
| `DatasetImporter`                | `DATASETIMPORTER`               | `RESULTREPO`   | Save      | `MolgenDB` |
| `PersistAllPatientsForAnalysis`  | `PERSISTALLPATIENTSFORANALYSIS` | `PERSISTREPO`  | Save      | `MolgenDB` |

`PersistAllPatientsForAnalysis` is routed, but the current `MolgenDB` implementation returns an error stating that the analysis-database feature is not activated.

`GetTemplateProcessList`, `GetProcessListByPatientId`, `GetFormListByProcessId`,
`GetFormFieldsByFormId`, `GetRecursiveFormFieldsByFormId`, `GetFieldExtension`, and
`GetViewByProcessIdRowCount`, `GetViewByProcessId`, and `DatasetExporter` in this table
describe temporary function/Protocol compatibility routes. Their REST paths use neutral
ProcessTracker adapters instead.

## Main-configuration mapping

A function becomes reachable through this plugin only when it is mapped in `function_modules`:

```json
{
  "function_modules": [
    [{ "key": "GetTemplateProcessList" }, "ProcessTracker"],
    [{ "key": "GetViewByProcessId" }, "ProcessTracker"],
    [{ "key": "PersistProcessForm" }, "ProcessTracker"],
    [{ "key": "DatasetImporter" }, "ProcessTracker"]
  ]
}
```

The complete list is present in `Config/config.json`, the environment-specific variants, and `deployment/config.json`.

## Runtime and directory layout

```text
deployment/<debug-or-release>/plugins/
├── libProcessTracker.<ext>
└── database/
    └── MolgenDB/
        ├── libMolgenDB.<ext>
        ├── config.json
        └── database.ini
```

`ProcessTracker` has no own configuration file. The selected database plugin owns its connection configuration.

## Build and staging

```bash
cargo build -p ProcessTracker
cargo build -p ProcessTracker --release
```

The repository's `make.sh` moves the resulting library from `target/<profile>/` into `deployment/<profile>/plugins/`.

## Testing

Plugin-local unit tests cover both process-list application services, the process/form-list, both
form-field services, and the field-extension service, empty patient results,
neutral row mapping, typed parameters, and expected result schemas. Live database execution still
requires an integration environment. Additional coverage is needed for the remaining function
factory, legacy Protocol path, error propagation, and concurrent requests.

Useful checks:

```bash
cargo check -p ProcessTracker --all-targets
cargo test -p ProcessTracker
cargo test -p MolgenDB
```

Database integration tests require a disposable Microsoft SQL Server instance and non-production credentials.

## Known limitations and safety notes

- All plugin-specific builders hard-code `MolgenDB`; `Onkostar` is not selected by any current ProcessTracker protocol.
- `UserApi::ApiCalls` currently invokes `ProcessTracker` through `apply_plugin()`. That function keeps the global plugin-manager mutex while `ProcessTracker::domainSetup()` and `ProcessTracker::apply()` resolve `MolgenDB` through the same manager. This is a re-entrant lock path and can deadlock. Use a request-scoped clone or redesign nested plugin resolution before relying on this path in production.
- The plugin stores request-specific database and operation state. Request-scoped cloning is safer than sharing one mutable instance across concurrent requests.
- `Send` and `Sync` are asserted manually with `unsafe`.
- The dynamic boundary uses ABI-v2 `InstantiateV2` with an opaque instance handle, C-compatible function table, serialized byte buffers, explicit buffer ownership, and panic containment. The internal Rust `IPlugin` trait does not cross the dynamic-library boundary.
- `PluginRuntime` retains the `libloading::Library` handle for the complete lifetime of the plugin instance. ABI-incompatible layout/calling-convention changes require a new ABI version and constructor symbol.

## Source layout

```text
Plugins/ProcessTracker/
├── Cargo.toml
├── build.rs
├── sql/                       # ProcessTracker-owned Molgen queries
└── src/
│   ├── Adapters/               # DatabaseContracts-to-domain mapping
│   ├── Application/            # Ports and services for migrated reads
│   ├── lib.rs
│   └── Functions/
        ├── Builder.rs
        └── mod.rs
```

## Related documentation

- [EZF-Backend plugin system](../../README.md#plugin-system)
- [MolgenDB plugin](../Database/MolgenDB/README.md)
- [Onkostar plugin](../Database/Onkostar/README.md)
- [VariantFilter plugin](../VariantFilter/README.md)
- [Domain-neutral database plugin architecture](../../docs/DATABASE_PLUGIN_ARCHITECTURE.md)
