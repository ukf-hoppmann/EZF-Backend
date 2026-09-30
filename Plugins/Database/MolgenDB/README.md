# MolgenDB Plugin

This document describes the cleaned-up architecture of the MSSQL database plugin.

`MolgenDB` ist das Microsoft-SQL-Server-Plugin für den generischen `DatabaseContracts`-Datenbankzugriff.
Die fachlichen SQL-Statements und Row-Mappings verbleiben in den jeweiligen Application-/Adapter-Schichten.

## Architecture

```mermaid
flowchart TB
    Adapters["PatientManager / ProcessTracker / VariantFilter Adapter"] --> Contracts["DatabaseContracts"]
    Contracts --> Plugin["MolgenDB Plugin"]
    Plugin --> Infra["Common MSSQL Connection Factory"]
    Infra --> Pool["langlebiger MssqlClient / Connection Pool"]
    Pool --> DB[(Microsoft SQL Server)]
```

MolgenDB contains only:

- Plugin lifecycle and configuration loading
- generic query/execute execution
- typed `DatabaseValue` parameter binding
- decoding of caller-declared result columns
- mapping database errors to `DatabaseError`

MolgenDB deliberately contains no patient, process, filter, or application cache models.

## Connection lifecycle

The MSSQL client is created on the first database operation and then reused by the MSSQL infrastructure. `MssqlClient` owns the connection pool internally, so later operations do not create a new pool per request.

`removeConnector()` releases the long-lived client during plugin unload and is idempotent.

`on_load_with_host()` validates the plugin configuration first. The actual DB connection is established lazily on the first `execute_database()` call.

## Cache

The former MolgenDB result/filter cache has been removed completely. It contained application-specific structures such as patient counts, process-view rows, and filter state and was no longer part of the productive path after the application-layer migrations.

A domain cache can be introduced later where the cached data is owned, for example in PatientManager or ProcessTracker. The database adapter remains cache-free.

## Configuration

The plugin directory must contain at least:

```text
deployment/<profil>/plugins/database/MolgenDB/
├── libMolgenDB.<ext>
├── config.json
└── database.ini
```

`config.json` contains the technical MSSQL configuration. Placeholders such as `{USERNAME}` and `{DBSERVER}` can be resolved at runtime from `database.ini`.

## Source structure

```text
Plugins/Database/MolgenDB/
├── Cargo.toml
├── build.rs
├── config.json
└── src/
    ├── GenericDatabase.rs
    └── lib.rs
```

The former `Filtering/`, `InternalData/`, and `EnumHelpers.rs` modules were removed.

## Build and tests

```bash
cargo check -p MolgenDB --all-targets
cargo test -p MolgenDB
cargo build -p MolgenDB --release
```

Live database integration tests should use a dedicated non-production database only.
