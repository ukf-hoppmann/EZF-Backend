# Domain-neutral database plugin architecture

[Deutsche Fassung](DATABASE_PLUGIN_ARCHITECTURE_DE.md) · [Main documentation](../README.md)

This document describes the database-plugin boundary introduced for `VariantFilter` and the
current migration state of `MolgenDB` and `ProcessTracker`. The former shared `Entities` crate has been removed completely; domain models now live at their respective business boundaries. `PatientMaster` is the domain owner of patient master-data behavior; `UseCases::UserIdentity` remains a separate application boundary for user persistence.

## Goal

A database plugin provides technical database capabilities. It connects to a database, binds
parameters, executes statements, manages transactions, and decodes explicitly requested columns.
It must not need to understand the business use case that consumes those columns.

The migrated SNV path follows this rule:

- `DatabaseContracts` defines domain-neutral requests, values, results, and errors.
- `IPlugin::execute_database` exposes an optional database capability.
- `MolgenDB::GenericDatabase` implements that capability for Microsoft SQL Server.
- the `VariantFilter` Molgen adapter owns the SNV query and payload extraction; database-plugin loading and execution are delegated to the shared Infrastructure executor.
- the `VariantFilter` application service owns validation, normalization, and cache publication.

Both ProcessTracker process-list reads, the process/form-list read, the direct and recursive
form-field reads, the field-extension read, and both process-view reads use the neutral capability.
`PatientMaster` owns the patient list, row-count, and patient-persistence use cases, their query/filter
semantics, SQL assets, and result mapping inside the domain plugin. It invokes the neutral database
capability via `PluginContracts` and `DatabaseContracts`; patient behavior is not an Infrastructure-owned service. User persistence is deliberately separate: `UseCases::UserIdentity`
owns that application contract and `Infrastructure::UserIdentity` provides its active adapter.
Legacy compatibility paths remain available for the slices not yet migrated.

## Current topology

```mermaid
flowchart TB
    API["VariantFilter endpoint"] --> Load["SNV load service"]
    Load --> Port["SnvLoadSource"]
    Port --> Adapter["VariantFilter Molgen adapter"]
    Adapter --> Exec["Infrastructure database-plugin executor"]
    Exec --> Contracts["DatabaseContracts"]
    Contracts --> Generic["MolgenDB GenericDatabase"]
    Generic --> MSSQL[(Microsoft SQL Server)]
    PT["ProcessTracker migrated reads/writes"] --> PTAdapter["ProcessTracker Molgen adapters"]
    PTAdapter --> Exec
    PM["PatientMaster domain plugin"] --> HostCap["PluginHost host-service DB capability"]
    HostCap --> Exec
    UserIdentity["UseCases::UserIdentity"] --> UserAdapter["Infrastructure::UserIdentity adapter"]
    UserAdapter --> Exec
    Remaining["Remaining ProcessTracker reads/writes"] --> Legacy["Protocol and repositories"]
    Legacy --> Molgen["MolgenDB legacy dispatch"]
    Molgen --> MSSQL
```

## Shared database execution boundary

`Infrastructure::Datasource::DatabaseExecutor` remains the runtime boundary for the migrated
`UserIdentity`, `ProcessTracker`, and `VariantFilter` adapters. `PatientMaster` accesses the same
neutral database capability through the plugin host's registered host-service capability. It does not identify a concrete database
implementation such as MolgenDB. During API startup, the composition root explicitly discovers and loads
database plugins below the runtime `plugins/database` directory and verifies that exactly one DataSource
plugin is registered. Startup does not probe SQL Server, so the API process can start before the database
container is ready. `/readyz` remains the runtime readiness gate and includes a live database probe; it
returns `503` while the database is unreachable and can recover when a later probe succeeds. Request-time
database execution only resolves the already-loaded, unique plugin whose manifest declares
`PluginKind::DataSource`; it never mutates the plugin registry through lazy loading. The unique
DataSource selection is prepared when plugins are registered or removed, so requests do not rescan all
loaded plugins. At the host-service ABI, request JSON bytes are forwarded directly. Successful response bytes are
copied into host-owned memory and the original ABI buffer is released using the DataSource plugin
allocator. The host-owned copy is then returned without materializing and re-serializing the full
`DatabaseResponse` object graph. Error envelopes are
still normalized to the established `DatabaseError` format, cancellation remains bound to the plugin
call, and every ABI buffer is freed by the allocator that owns it. Standalone CLI entry points
explicitly initialize the database capability before running database operations. The adapters remain
responsible for SQL construction, parameter mapping, and domain/result mapping.

## Responsibilities

| Component                          | Owns                                                                                                         | Must not own                                                        |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------- |
| `DatabaseContracts`                | scalar types, parameters, query/execute requests, result sets, execution results, database errors            | SNV, process, API, or cache concepts                                |
| `PluginContracts::IPlugin`         | optional `execute_database` capability and its unsupported default                                           | SQL or result mapping                                               |
| `MolgenDB::GenericDatabase`        | connection, transaction, binding, execution, typed decoding                                                  | SNV SQL or domain DTOs                                              |
| `VariantFilter::Adapters::Molgen`  | SNV SQL, patient-ID encoding, requested columns, payload extraction                                          | plugin loading, cache transactions, and domain validation           |
| `VariantFilter::Application::load` | request checks, load ticket, normalization, model validation, cache publication                              | connector details                                                   |
| `PatientMaster`                    | patient master-data use cases, filter/query semantics, SQL assets, result mapping, patient endpoint contract | HTTP/Rocket, connection management, generic database implementation |
| `UseCases::UserIdentity`           | user-persistence application contract and user model                                                         | patient master-data behavior and SQL adapter details                |
| `Infrastructure::UserIdentity`     | concrete user-persistence adapter and wiring                                                                 | patient endpoints and domain rules                                  |
| `ProcessTracker`                   | process use cases, SQL, and result mapping in its adapters                                                   | plugin loading and generic database execution                       |
| Domain models                      | live in their respective use-case or plugin boundaries                                                       | centralized legacy DTO collection                                   |

## Database contracts

The `DatabaseContracts` workspace crate contains:

- `DatabaseType` and `DatabaseValue`, including typed `NULL` values;
- `DatabaseParameter` for positional parameters;
- `QueryRequest` with statement, parameters, and expected result columns;
- `ExecuteRequest` with statement and parameters;
- `ResultSet`, `DatabaseRow`, and `DatabaseColumn`;
- `ExecutionResult { rows_affected }`;
- `DatabaseError` with `Unsupported`, `InvalidRequest`, `Connection`, `Query`, and `Decode` kinds.

The caller declares each expected result column with a name and `DatabaseType`. This allows the
database plugin to decode rows without importing a business-specific row model.

## Plugin capability

`PluginContracts/src/IPlugin.rs` defines:

```rust
fn execute_database(
    &self,
    request: DatabaseRequest,
    cancellation: &PluginCancellation,
) -> Result<DatabaseResponse, DatabaseError>;
```

The default returns `Unsupported`, so non-database plugins do not need a dummy implementation.
`MolgenDb` overrides the method and delegates to `GenericDatabase::execute`.

This method is part of the dynamic Rust trait-object boundary. Host and plugins must therefore be
rebuilt and deployed together after changes to `IPlugin` or `DatabaseContracts`.

## Generic MolgenDB execution

`Plugins/Database/MolgenDB/src/GenericDatabase.rs`:

1. creates the configured connector;
2. converts every `DatabaseValue` into a typed SQL parameter;
3. begins a transaction;
4. executes a query or statement;
5. decodes only the columns requested by the caller;
6. commits on success and attempts rollback on query or decode failure;
7. returns a neutral `DatabaseResponse`.

MolgenDB does not inspect the business meaning of a statement or result column in this path.

## VariantFilter adapter and load service

`Plugins/VariantFilter/src/Adapters/Molgen.rs` implements the `SnvLoadSource` application port. It
loads `Plugins/VariantFilter/sql/snv_loaded.sql`, serializes patient IDs into one bound text
parameter, requests one `payload: Text` column, invokes `MolgenDB::execute_database`, and validates
the response shape.

The SQL payload is a private contract between this adapter and
`Application::snvloader::normalize_snv_payload`. It is not part of MolgenDB or
`DatabaseContracts`.

`Application::load::load_snvs_with` performs the use case:

1. validate owner and patient IDs;
2. begin a cache load and obtain a ticket;
3. call `SnvLoadSource`;
4. normalize and validate the payload;
5. preserve the existing cache when an analysis is missing;
6. publish only a complete, valid `SnvDataset`;
7. abort the in-progress load when an error occurs.

The active endpoint path no longer decodes a `ResultDataRepository`, performs an `Any` downcast, or
routes SNV loading through `KindOfUserFunction`.

## Migration state

| Change                                                                | State                               |
| --------------------------------------------------------------------- | ----------------------------------- |
| Neutral database contracts                                            | active                              |
| Generic Query/Execute capability in MolgenDB                          | active                              |
| VariantFilter Molgen adapter                                          | active                              |
| SNV load application service                                          | active                              |
| `SNVLOAD` and `SNVCACHE` removed from the global `KindOfUserFunction` | complete                            |
| SNV route removed from the active MolgenDB module graph               | complete                            |
| ProcessTracker template-list read                                     | active neutral adapter              |
| ProcessTracker patient-process-list read                              | active neutral adapter              |
| ProcessTracker process/form-list read                                 | active neutral adapter              |
| ProcessTracker form-field read                                        | active neutral adapter              |
| ProcessTracker recursive form-field read                              | active neutral adapter              |
| ProcessTracker field-extension read                                   | active neutral adapter              |
| ProcessTracker process-view row-count read                            | active neutral adapter              |
| ProcessTracker process-view read                                      | active neutral adapter              |
| ProcessTracker dataset export                                         | active neutral adapter              |
| Remaining ProcessTracker conversion                                   | pending; legacy path remains active |
| Physical deletion of every dormant SNV legacy source file             | complete                            |

The migrated REST endpoints no longer use `PROCESSLISTTEMPLATES`, `PROCESSLISTBYPATIENTID`,
`FORMLISTBYPROCESSID`, `FORMFIELDSBYFORMID`, `RECURSIVEFORMFIELDSBYFORMID`, `FIELDEXTENSION`, or
`VIEWBYPROCESSIDROWCOUNT`, `VIEWBYPROCESSID`, or `DATASETEXPORTER`; all nine legacy dispatches remain temporarily compiled for
function-based compatibility calls. The previous VariantFilter Protocol implementation has been physically removed. Its endpoint-local
application service and Molgen adapter are the only SNV implementation in the VariantFilter module.
The old MolgenDB genetic transformation remains a separate legacy artifact until the corresponding
database-side cleanup is scheduled.

## PatientMaster ownership boundary

The `PatientMaster` dynamic domain plugin owns `/getTableRowCount`, `/getPatientList`, and
`/persistPatient`. Its `Api` module validates endpoint input; `Application` defines the patient use
cases; `Entities` owns `PatientCore` and related domain data; `Adapters` owns patient SQL and the
mapping to neutral database contracts. `MolgenDB` remains unaware of patient-specific semantics.

The user-persistence path used during authentication and CLI system-user creation remains under
`UseCases::UserIdentity` and `Infrastructure::UserIdentity`. This is a separate concern and should not
be folded into the patient plugin merely because the tables are related.

## Rules for new database-backed use cases

1. Define an application port in the consuming domain plugin.
2. Keep business SQL and result interpretation in a domain-owned adapter.
3. Translate inputs into typed `DatabaseParameter` values.
4. Declare every expected result column explicitly.
5. Invoke `execute_database` through the plugin factory.
6. Validate response variant, row count, column name, type, and `NULL` handling.
7. Translate the neutral response into an application type at the adapter boundary.
8. Keep API, cache, and domain orchestration in an application service.
9. Do not add a global `KindOfUserFunction` solely for a plugin-local endpoint.

Business SQL must be selected by trusted application code; `execute_database` is an internal
capability, not a general-purpose SQL-over-HTTP endpoint.

## ProcessTracker migration direction

ProcessTracker can migrate incrementally:

1. select one ProcessTracker use case;
2. define a plugin-local application port;
3. move its SQL and mapping into a ProcessTracker-side Molgen adapter;
4. call the neutral database capability;
5. remove the corresponding Protocol/Repository dependency;
6. delete the old MolgenDB transformation only after regression tests pass.

The current Protocol path must remain documented and operational until its final consumer has been
migrated.

## Verification

```bash
cargo test -p DatabaseContracts
cargo test -p VariantFilter
cargo check -p MolgenDB --all-targets
cargo check -p ProcessTracker --all-targets
```

Integration tests should also verify parameter binding and the private VariantFilter payload
contract against a dedicated non-production MSSQL database.

## Relevant files

| Purpose                                         | Path                                               |
| ----------------------------------------------- | -------------------------------------------------- |
| Neutral contracts                               | `DatabaseContracts/src/lib.rs`                     |
| Plugin capability                               | `PluginContracts/src/IPlugin.rs`                   |
| Generic MSSQL execution                         | `Plugins/Database/MolgenDB/src/GenericDatabase.rs` |
| MolgenDB capability implementation              | `Plugins/Database/MolgenDB/src/lib.rs`             |
| VariantFilter application port and load service | `Plugins/VariantFilter/src/Application/load.rs`    |
| VariantFilter Molgen adapter                    | `Plugins/VariantFilter/src/Adapters/Molgen.rs`     |
| VariantFilter-owned SQL                         | `Plugins/VariantFilter/sql/snv_loaded.sql`         |
| ProcessTracker read ports and services          | `Plugins/ProcessTracker/src/Application/`          |
| ProcessTracker Molgen adapters                  | `Plugins/ProcessTracker/src/Adapters/`             |
| ProcessTracker-owned SQL                        | `Plugins/ProcessTracker/sql/`                      |
