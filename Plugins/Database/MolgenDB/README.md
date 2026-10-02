# MolgenDB plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../../README.md) · [Database plugin architecture](../../../docs/DATABASE_PLUGIN_ARCHITECTURE.md)

`MolgenDB` is the technical Microsoft SQL Server data-source plugin. It executes neutral `DatabaseContracts` requests and deliberately contains no patient/process/filter application models.

## Status

| Property | Current value |
| --- | --- |
| Package | `MolgenDB` |
| Package version | `2.1.0` |
| Plugin kind | `DataSource` |
| Library type | Rust `cdylib` |
| Runtime name | `MolgenDB` |
| Logical contract | `6` |
| Stable ABI | V2 / `InstantiateV2` |
| Database technology | Microsoft SQL Server |

## Architecture

```mermaid
flowchart TB
    App[PatientManager / ProcessTracker / VariantFilter adapters] --> Contracts[DatabaseContracts]
    Contracts --> Host[PluginHost]
    Host --> Plugin[MolgenDB]
    Plugin --> Common[Common MSSQL infrastructure]
    Common --> Pool[Reusable MSSQL client/pool]
    Pool --> DB[(Microsoft SQL Server)]
```

MolgenDB is intentionally limited to:

- plugin lifecycle and configuration loading
- generic `Query` / `Execute` execution
- typed `DatabaseValue` parameter binding
- decoding caller-declared result columns
- mapping technical database failures to `DatabaseError`

It does **not** own patient, process, filter, or application-cache behavior.

## Database contract

The plugin accepts the neutral request model from `DatabaseContracts`:

```text
DatabaseRequest::Query
DatabaseRequest::Execute
```

Queries carry a SQL statement, typed parameters, and declared result columns. Execute operations carry a SQL statement and typed parameters and return `rows_affected`.

This keeps the data-source plugin independent of ProcessTracker and VariantFilter DTOs.

## Connection lifecycle

`on_load_with_host()` receives the plugin-directory location from the host, reads `config.json`, resolves configuration placeholders through `database.ini`, and creates the plugin-local Tokio runtime.

The actual MSSQL connector is created lazily when the first database operation runs. The shared Common MSSQL infrastructure owns a reusable connection pool rather than creating a new pool for every request.

On unload, PluginHost first quiesces admitted plugin calls. `MolgenDB::on_unload()` then closes the MSSQL connector and drops the Tokio runtime while the dynamic library is still loaded.

This ordering is deliberate: database worker threads and library code must stop before the DLL is detached.

## Configuration

Expected staged layout:

```text
deployment/<debug-or-release>/plugins/database/MolgenDB/
├── libMolgenDB.<ext>
├── config.json
└── database.ini
```

`config.json` contains technical parameters such as:

- SQL Server host and port
- authentication/TLS mode
- database name
- placeholder INI file name
- connection retry count
- maximum pool size

The repository version uses `database.ini` placeholder keys such as `USERNAME`, `PASSWORD`, `DBSERVER`, and `DATABASENAME`.

Do not store real database credentials in source control. The supplied archive contains credential material that must be rotated before deployment.

## Caching

MolgenDB is intentionally cache-free. Application-specific caching belongs with the component that owns the relevant domain semantics, for example VariantFilter session caches or future application-level caches.

## Build

```bash
cargo build -p MolgenDB
cargo build -p MolgenDB --release
```

Checks/tests in a provisioned environment:

```bash
cargo check -p MolgenDB --all-targets
cargo test -p MolgenDB
```

Real database integration requires a disposable, non-production SQL Server environment.

## Runtime and ABI notes

- Database calls cross the dynamic boundary via ABI V2 and serialized `DatabaseRequest` payloads.
- The plugin receives a host-supplied cooperative cancellation token and should return when cancellation is observed at safe interruption points.
- `PluginHost` does not terminate arbitrary database threads forcefully.
- The library remains loaded until lifecycle shutdown is complete.
- Changes to ABI layout or calling convention require a new ABI version and constructor symbol.

## Source structure

```text
Plugins/Database/MolgenDB/
├── Cargo.toml
├── build.rs
├── README.md
├── README_DE.md
├── config.json
├── database.ini
├── database_*.ini            # environment/local examples
└── src/
    ├── GenericDatabase.rs
    └── lib.rs
```
