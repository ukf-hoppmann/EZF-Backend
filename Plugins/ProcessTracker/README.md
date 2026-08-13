# ProcessTracker plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../README.md)

`ProcessTracker` is the primary domain-routing plugin in the checked-in deployment configuration. It converts configured function names into internal `Protocol` objects and delegates database-backed requests to the `MolgenDB` plugin.

## Status

| Property                           | Value                                                                              |
| ---------------------------------- | ---------------------------------------------------------------------------------- |
| Cargo package                      | `ProcessTracker`                                                                   |
| Package version                    | `3.0.14`                                                                           |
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

No plugin-local tests are present in `Plugins/ProcessTracker`. Add focused tests for the function factory, protocol fields, parameter-prefix handling, database delegation, error propagation, and concurrent requests.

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
- Dynamic Rust trait objects require host and plugins to be built with a compatible toolchain and dependency graph.
- The current loader does not retain the `libloading::Library` handle for the lifetime of the plugin object.

## Source layout

```text
Plugins/ProcessTracker/
├── Cargo.toml
├── build.rs
└── src/
    ├── lib.rs
    └── Functions/
        ├── Builder.rs
        └── mod.rs
```

## Related documentation

- [EZF-Backend plugin system](../../README.md#plugin-system)
- [MolgenDB plugin](../Database/MolgenDB/README.md)
- [Onkostar plugin](../Database/Onkostar/README.md)
- [VariantFilter plugin](../VariantFilter/README.md)
