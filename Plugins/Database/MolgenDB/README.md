# MolgenDB plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../../README.md)

`MolgenDB` is the Microsoft SQL Server database plugin used by `ProcessTracker` and
`VariantFilter`. It currently exposes two paths: the existing Protocol/Repository dispatch used by
the remaining ProcessTracker use cases and a domain-neutral Query/Execute capability used by the
VariantFilter adapters and ProcessTracker's migrated read adapters.

## Status

| Property            | Value                                             |
| ------------------- | ------------------------------------------------- |
| Cargo package       | `MolgenDB`                                        |
| Package version     | `2.0.0`                                           |
| Plugin kind         | database/data-source plugin                       |
| Library type        | Rust `cdylib`                                     |
| Runtime name        | `MolgenDB`                                        |
| Database            | Microsoft SQL Server                              |
| Default feature     | `support_cache`                                   |
| Alternative feature | `no_cache_support`                                |
| Runtime directory   | `deployment/<profile>/plugins/database/MolgenDB/` |

Exactly one cache feature must be enabled. Building with both or neither is rejected at compile time.

## Architecture

```mermaid
flowchart TB
    DomainAdapters["VariantFilter and ProcessTracker adapters"] --> Contracts["DatabaseContracts"]
    Contracts --> Generic["execute_database / GenericDatabase"]
    PT["ProcessTracker"] --> Protocol["Protocol and repositories"]
    Protocol --> Dispatch["LoadResponse / SaveResponse"]
    Generic --> DB[(Microsoft SQL Server)]
    Dispatch --> DB
```

The neutral path binds parameters and decodes caller-declared columns without importing domain
models. The legacy path still maps ProcessTracker protocols to shared repositories and
transformations. It remains active until ProcessTracker has been migrated use case by use case.

`on_load()` reads and parses `config.json`; it does not prove that the database is reachable. A
connector is established when either execution path handles a request. `domainSetup()` applies only
to the legacy Protocol path.

## Configuration files

The plugin expects both files beside the staged library:

```text
deployment/<profile>/plugins/database/MolgenDB/
├── libMolgenDB.<ext>
├── config.json
└── database.ini
```

Sanitized `config.json` example:

```json
{
  "user": "{USERNAME}",
  "password": "{PASSWORD}",
  "dbserver": "{DBSERVER}",
  "port": "1433",
  "tls": 3,
  "auth_type": "serverauth",
  "connection_string": null,
  "database_name": "{DATABASENAME}",
  "placeholderinifile": "database.ini",
  "limitation": 30,
  "max_connection_trials": 3,
  "max_poolsize": 10
}
```

Sanitized `database.ini` format:

```text
USERNAME|service_account
PASSWORD|replace-at-runtime
DBSERVER|sql.example.org
DATABASENAME|ezf
```

The connector replaces the `{USERNAME}`, `{PASSWORD}`, `{DBSERVER}`, and `{DATABASENAME}` placeholders with values from that file. Keep `database.ini` outside version control and mount or generate it with restrictive permissions.

Relevant fields:

| Field                   | Meaning                                                                                             |
| ----------------------- | --------------------------------------------------------------------------------------------------- |
| `tls`                   | Tiberius encryption level: source comments describe `0=Off`, `1=On`, `2=NotSupported`, `3=Required` |
| `auth_type`             | `auto`, SQL Server authentication, or NTLM according to the connector parser                        |
| `connection_string`     | optional explicit connection string; otherwise individual fields are used                           |
| `limitation`            | default row/page limitation used by query handling                                                  |
| `max_connection_trials` | connection retry count, with a minimum of one                                                       |
| `max_poolsize`          | maximum pool size                                                                                   |

## Supported load functions

The active `LoadResponse` dispatch supports these user functions:

| Repository     | User functions                                                                                                                                                                   |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `COREDATAREPO` | `PATIENTLIST`, `PROCESSLISTTEMPLATES`, `PROCESSLISTBYPATIENTID`, `FORMLISTBYPROCESSID`, `FORMFIELDSBYFORMID`, `RECURSIVEFORMFIELDSBYFORMID`, `FIELDEXTENSION`, `VIEWBYPROCESSID` |
| `RESULTREPO`   | `DATASETEXPORTER`, `TABLEROWCOUNT`, `VIEWBYPROCESSIDROWCOUNT`                                                                                                                    |

Both cache modes implement the same public dispatch; the cache-enabled path additionally stores selected patient-count and complex-patient-row filter results.
`VIEWBYPROCESSIDROWCOUNT` remains here only as a compatibility route; the ProcessTracker REST
endpoint now uses its plugin-local adapter through the generic database capability.
The same applies to `VIEWBYPROCESSID`: its REST endpoint now requests a stable normalized result
schema and assembles the domain view inside ProcessTracker.
`DATASETEXPORTER` is likewise retained only for compatibility; `UserApi` now invokes the
ProcessTracker `/exportDataset` endpoint.

## Supported save functions

| Repository    | User functions                                                 |
| ------------- | -------------------------------------------------------------- |
| `PERSISTREPO` | `FORMBYPATIENTID`, `RECURSIVEFORMBYPATIENTID`, `SINGLEPATIENT` |
| `RESULTREPO`  | `DATASETIMPORTER`, `PROCSSTEMPLATEIMPORTER`, `SINGLEUSER`      |

`PERSISTALLPATIENTSFORANALYSIS` currently returns an error repository because the analysis-database feature is not active in this codebase.

Write operations run through repository transaction macros and invoke transformation modules for insert/update behavior.

## Generic database capability

MolgenDB exposes domain-neutral query and execute operations through `DatabaseContracts`.
Callers provide typed parameters and an expected result-column schema; MolgenDB returns typed
rows or an affected-row count. SNV SQL remains in VariantFilter; process-list and process-form SQL
plus the direct and recursive form-field and field-extension SQL, option/value queries, and their
row mappings now belong to ProcessTracker.
None of these concerns belongs to this
database plugin.

The capability is exposed as `IPlugin::execute_database`. Its implementation in
`src/GenericDatabase.rs` validates non-empty statements, binds typed values (including typed
`NULL`), runs the operation in a transaction, and maps connection, query, and decode failures to
`DatabaseError`. It is an internal plugin capability and must not be exposed as arbitrary SQL over
HTTP.

See [Domain-neutral database plugin architecture](../../../docs/DATABASE_PLUGIN_ARCHITECTURE.md)
for contracts, ownership rules, migration state, and the ProcessTracker migration direction.

## Cache features

Default build:

```bash
cargo build -p MolgenDB
```

Explicit cache-enabled build:

```bash
cargo build -p MolgenDB --no-default-features --features support_cache
```

Cache-free build:

```bash
cargo build -p MolgenDB --no-default-features --features no_cache_support
```

The cache implementation is process-local and keyed by user, function, page/start row, and filter URI. Sorting can disable cache reuse, and write events invalidate affected cached datasets.

## SQL and transformation layout

```text
Plugins/Database/MolgenDB/
├── sqlscripts/
│   ├── read/                  # embedded/select queries
│   └── write/                 # insert/update queries
└── src/
    ├── DataAccess/            # readers and embedded SQL assets
    ├── Filtering/             # optional filter/result caches
    ├── InternalData/          # database-facing models
    ├── Transformation/        # query and write transformations
    ├── LoadResponse.rs
    ├── SaveResponse.rs
    └── lib.rs
```

## Build, runtime dependencies, and tests

```bash
cargo check -p MolgenDB --all-targets
cargo test -p MolgenDB
cargo build -p MolgenDB --release
```

A production build needs the platform's required SQL Server/ODBC libraries, network reachability, trusted TLS material, and a least-privilege database account. Execute live integration tests only against disposable or dedicated non-production databases.

## Known limitations and safety notes

- The checked-in archive contains database configuration files. Treat any real credentials that were ever stored there as exposed and rotate them.
- `on_load()` marks the plugin loaded after configuration parsing, before a successful connection attempt.
- Several request and transformation paths still use `unwrap()`, `expect()`, `unimplemented!()`, or leaked error strings. Malformed input can therefore become a panic or memory leak instead of a typed error.
- Caches are process-local and are neither distributed nor durable.
- `Send` and `Sync` are implemented manually with `unsafe`.
- The shared Rust trait-object ABI and plugin-library lifetime limitations from the main README apply.
- The Protocol/Repository path is still required by ProcessTracker; MolgenDB is therefore not yet
  entirely free of shared domain and repository types.
- Dormant genetic source files still exist in the tree but are no longer part of MolgenDB's active
  module graph. New code must use the neutral capability instead of reviving those files.

## Related documentation

- [ProcessTracker plugin](../../ProcessTracker/README.md)
- [VariantFilter plugin](../../VariantFilter/README.md)
- [Domain-neutral database plugin architecture](../../../docs/DATABASE_PLUGIN_ARCHITECTURE.md)
- [EZF-Backend plugin system](../../../README.md#plugin-system)
