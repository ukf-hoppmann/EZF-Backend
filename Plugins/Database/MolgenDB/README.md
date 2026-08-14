# MolgenDB plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../../README.md)

`MolgenDB` is the Microsoft SQL Server database plugin used by the current `ProcessTracker` protocols and by `VariantFilter`'s SNV source. It converts database requests into repository responses, executes read and write transformations, and optionally caches selected filtered result sets.

## Status

| Property            | Value                                             |
| ------------------- | ------------------------------------------------- |
| Cargo package       | `MolgenDB`                                        |
| Package version     | `3.0.16`                                          |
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
flowchart LR
    Domain[ProcessTracker or VariantFilter source]
    Protocol[Database Protocol]
    Plugin[MolgenDB]
    Request[BuildDatabaseRequestHandler]
    Connector[MSSQL connector]
    Load[LoadResponse]
    Save[SaveResponse]
    SQL[Embedded SQL and transformations]
    DB[(Microsoft SQL Server)]
    Repo[Core / Result / Persist / Error repository]

    Domain --> Protocol --> Plugin
    Plugin --> Request
    Plugin --> Connector --> DB
    Request --> Load
    Request --> Save
    Load --> SQL --> DB
    Save --> SQL --> DB
    Load --> Repo
    Save --> Repo
```

`on_load()` reads and parses `config.json`; it does not prove that the database is reachable. A connector is established when `apply()` executes a request. `domainSetup()` converts the incoming `Protocol` into a database request.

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
| `RESULTREPO`   | `SNVLOAD`, `DATASETEXPORTER`, `TABLEROWCOUNT`, `VIEWBYPROCESSIDROWCOUNT`                                                                                                         |

Both cache modes implement the same public dispatch; the cache-enabled path additionally stores selected patient-count and complex-patient-row filter results.

## Supported save functions

| Repository    | User functions                                                 |
| ------------- | -------------------------------------------------------------- |
| `PERSISTREPO` | `FORMBYPATIENTID`, `RECURSIVEFORMBYPATIENTID`, `SINGLEPATIENT` |
| `RESULTREPO`  | `DATASETIMPORTER`, `PROCSSTEMPLATEIMPORTER`, `SINGLEUSER`      |

`PERSISTALLPATIENTSFORANALYSIS` currently returns an error repository because the analysis-database feature is not active in this codebase.

Write operations run through repository transaction macros and invoke transformation modules for insert/update behavior.

## SNV source path

For `SNVLOAD`, the plugin:

1. accepts the requested patient UUIDs;
2. resolves one current analysis selection per patient using the current temporary selection logic;
3. executes parameterized, read-only SQL against the SNV tables;
4. normalizes rows into ID-keyed JSON maps and fixed-width hash values;
5. returns `SnvLoadReadResult { raw_data, selections }` to `VariantFilter`;
6. suppresses `raw_data` when any patient has no selected analysis, allowing VariantFilter to preserve the previous cache generation.

The plugin-local tests verify parameterization, read-only SQL intent, deterministic selection order, JSON normalization, and malformed hash rejection. They do not establish a live database connection.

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

## Related documentation

- [ProcessTracker plugin](../../ProcessTracker/README.md)
- [VariantFilter plugin](../../VariantFilter/README.md)
- [EZF-Backend plugin system](../../../README.md#plugin-system)
