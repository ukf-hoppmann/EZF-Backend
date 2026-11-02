# Database plugin architecture

> Source snapshot: 2 November 2026. This document describes the checked-in implementation. It does not imply that a proposed `EZF-Plugin-Platform` repository already exists.

## 1. Purpose and ownership

The database plugin boundary separates domain behavior from database-driver behavior. Domain plugins express database work through `DatabaseContracts`; a `DataSource` plugin executes those requests against a concrete database. The host brokers the capability between the two.

The current implementation has two distinct plugin kinds:

- **Domain** — owns business use cases, domain models, validation and endpoint behavior. It may request database operations through the host capability.
- **DataSource** — owns the concrete database connection/driver and implements the database request contract. It is not an HTTP/API plugin and is not exposed by `/pluginCatalog`.

The backend does not inject a SQL Server client, ORM model or `MolgenDB` type into a Domain plugin.

## 2. Runtime composition

```text
UserApi / Domain plugin
        │  DatabaseRequest
        ▼
PluginContracts database capability
        │  host callback / ABI V2
        ▼
PluginHostInstance (one host's dispatcher)
        │
        ▼
selected DataSource plugin
        │
        ▼
Database driver / SQL Server
```

The database capability belongs to a `PluginHostInstance`. `PluginHostInstance::with_database_plugin` succeeds only when exactly one DataSource plugin is registered. It returns an error when none or more than one are available. The host does not silently choose between multiple database providers.

A host instance owns its plugin registry/catalog, database capability, and per-library lifecycle-operation guards. Independent host instances can have different plugin roots and callbacks. The ABI V2 callback has no user-data pointer, so the host uses a thread-local invocation scope containing a weak reference to the correct host dispatcher. That is a scoped routing mechanism, not a process-global database registry.

The backend composition root registers the database executor callback before plugin loading. `Infrastructure::MainSetup::prepare_startup` wires the backend `DatabaseExecutor` to the explicit host instance. The runtime itself does not read `ApplicationConfig` or environment variables.

## 3. DatabaseContracts

The contracts are in `Plugin-SDK/DatabaseContracts` and define data, not a driver:

- `DatabaseRequest::Query(QueryRequest)` — SQL statement, typed parameters and declared result columns.
- `DatabaseRequest::Execute(ExecuteRequest)` — SQL statement and typed parameters.
- `DatabaseResponse::Query(ResultSet)` — rows made up of named, typed `DatabaseValue`s.
- `DatabaseResponse::Execute(ExecutionResult)` — affected-row count.
- `DatabaseError` — categorized as `Unsupported`, `InvalidRequest`, `Connection`, `Query` or `Decode`.

Supported database values/types are `Bool`, `I16`, `I32`, `I64`, `F32`, `F64`, `Text`, `Bytes`, `Uuid`, `Date`, `Time` and `DateTime`, including typed null values. The request/response types are serializable and are used across the ABI/IPC boundary; Rust-specific driver types do not cross that boundary.

Example query construction:

```rust
use PluginContracts::DatabaseContracts::{
    DatabaseParameter, DatabaseRequest, DatabaseValue, QueryRequest, ResultColumn, DatabaseType,
};

let request = DatabaseRequest::Query(QueryRequest {
    statement: "SELECT patient_id FROM patient WHERE patient_id = @id".to_owned(),
    parameters: vec![DatabaseParameter::new(DatabaseValue::Uuid(patient_id))],
    columns: vec![ResultColumn::new("patient_id", DatabaseType::Uuid)],
});
```

The SQL parameter syntax and mapping must be supported by the selected DataSource implementation. A Domain plugin should not assume that every database driver uses the same SQL dialect.

## 4. Current DataSource: MolgenDB

`Plugins/Database/MolgenDB` is the current DataSource implementation. Its manifest has `PluginKind::DataSource` and no HTTP endpoints. It owns the MSSQL connector and translates `DatabaseContracts` requests into driver calls and typed results.

The deployed plugin directory is expected to contain the dynamic library together with `config.json` and `database.ini`. The plugin obtains its directory from host services and resolves the configured connection settings there. The configuration can reference the database ini placeholders `USERNAME`, `PASSWORD`, `DBSERVER` and `DATABASENAME`; connection details are not part of the Domain plugin contract.

The MSSQL connection pool is initialized lazily on the first database operation and reused by the plugin. On unload, the plugin closes the connector and drops its local Tokio runtime after the host has quiesced active calls. The pool is owned by MolgenDB, not shared as an application-global connection pool with Domain plugins.

## 5. Loading and readiness

The database plugin root is `<plugin_root>/database`. The host enumerates its child directories (sorted) and attempts to load shared libraries from each child directory using the normal platform-specific plugin loader. The expected packaged layout is therefore similar to:

```text
plugins/
├── PatientMaster.<shared-library-extension>
├── ProcessTracker.<shared-library-extension>
├── VariantFilter.<shared-library-extension>
└── database/
    └── MolgenDB/
        ├── MolgenDB.<shared-library-extension>
        ├── config.json
        └── database.ini
```

The exact library filename is platform/build-specific. Domain plugins are loaded from the configured plugin root; database plugins are loaded from the `database` child directories.

Startup distinguishes plugin composition from live database connectivity:

1. API/domain plugins are loaded with the current optional-load policy.
2. DataSource plugins are loaded from `<plugin_root>/database`.
3. Startup requires exactly one DataSource plugin to be selectable. Missing or multiple DataSources are composition errors.
4. Startup validates that the required API endpoint set exists and its owning plugins are healthy.
5. Startup deliberately does **not** run the SQL connectivity probe. This allows the backend process to start while SQL Server is still initializing.
6. `/readyz` calls `PluginHostInstance::check_database_readiness`, which executes `SELECT 1` and expects exactly one result row. Until the query succeeds, `/readyz` returns `503`.

A DataSource library that cannot be loaded is not equivalent to a temporarily unavailable SQL Server: the former is a startup/composition problem; the latter is represented by readiness and may recover without restarting the backend.

## 6. Domain plugin usage

A Domain plugin obtains the optional database capability in `IPlugin::on_load_with_host` and stores the supplied `PluginDatabaseCapability` in its instance. Its endpoint/application code calls the capability using `with_database_executor` and receives only the neutral database contract types.

Current examples:

- `PatientMaster` stores the capability and uses it for patient-list, row-count and persistence use cases.
- `ProcessTracker` stores the capability and uses it for process/form queries and persistence.
- `VariantFilter` stores the capability for SNV loading and filtering, and separately owns a session-aware cache.

The host must provide the capability before plugin load. Plugin implementations should treat a missing capability as an explicit error, not reach into backend internals or construct their own connection pool.

## 7. Operational and design invariants

- There is one selected DataSource per `PluginHostInstance` in the current composition model.
- `DatabaseContracts` is database-neutral; `MolgenDB` is an implementation, not a contract dependency of Domain plugins.
- The DataSource is not mounted as a REST route and is omitted from `/pluginCatalog`.
- Domain plugins do not receive raw browser cookies or identity-provider tokens through the database capability.
- Query parameters should be bound values, not concatenated user input.
- The host's `/readyz` database check verifies a real query, not merely that a DataSource manifest is loaded.
- Process execution uses a brokered database capability. It does not give Domain plugins a direct SQL connection.

## 8. Current SDK source alignment

The checked-in dependency graph currently contains a concrete synchronization discrepancy:

- The parent repository's `Plugin-SDK` submodule is at commit `2e6567790da42378b5a104d9fa2c334282249f2e`.
- `Plugins/VariantFilter/Cargo.toml` pins `PluginContracts` to SDK commit `adb73f66a562ff29152e393a9fa4f4823fd0b740`.
- The root `Cargo.lock` consequently contains both path-sourced and Git-sourced package identities for `PluginContracts`, `DatabaseContracts` and `PluginAbi`.

This does not by itself prove an ABI incompatibility: the dynamic-library boundary uses the versioned ABI and serialized contract payloads. It does mean that Rust crate identities and source revisions are not unified in the current workspace. Treat this as an outstanding dependency synchronization issue; align the VariantFilter pin and the parent SDK submodule together in a separate source change, then regenerate the lockfile and run the complete workspace/plugin tests. This documentation update intentionally does not modify those dependencies.

## 9. Source references


- `Plugin-SDK/DatabaseContracts/src/lib.rs` — typed database contract.
- `Plugin-SDK/PluginContracts/src/ApiContract.rs` — host-provided database capability.
- `PluginHost/src/PluginHostInstance/database.rs` — DataSource selection, loading and `SELECT 1` readiness check.
- `PluginHost/src/PluginHostInstance/mod.rs` — per-host database dispatcher.
- `Infrastructure/src/Datasource/DatabaseExecutor.rs` — backend database executor integration.
- `Infrastructure/src/MainSetup.rs` — startup callback registration.
- `Plugins/Database/MolgenDB/src/` — MSSQL DataSource implementation.
- `Plugins/PatientMaster/src/`, `Plugins/ProcessTracker/src/`, `Plugins/VariantFilter/src/` — Domain plugin consumers.
- `UserApi/src/ApiHelper/ApiStartUp.rs` and `UserApi/src/RestApi/StaticApi/mod.rs` — startup and readiness behavior.
