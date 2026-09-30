# MolgenDB plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../../README.md)

`MolgenDB` is the Microsoft SQL Server plugin for the database adapters of `PatientManager`,
`ProcessTracker`, and `VariantFilter`. Production access uses only the domain-neutral
`DatabaseContracts` Query/Execute capability. The former Protocol/Request/Repository dispatch has
been removed from the MolgenDB plugin.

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
    Adapters["PatientManager / ProcessTracker / VariantFilter adapters"] --> Contracts["DatabaseContracts"]
    Contracts --> Generic["IPlugin::execute_database / GenericDatabase"]
    Generic --> DB[(Microsoft SQL Server)]
```

The production path binds typed parameters and decodes caller-declared columns. MolgenDB no longer
contains a Protocol/Request/Response/Repository dispatch layer.

`on_load()` reads and parses `config.json`; it does not prove that the database is reachable. The
connector is established by `GenericDatabase::execute()` for each database operation.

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

## Active database capability

The domain-specific SQL statements and row mappings live in the respective application/adapter
layers. MolgenDB is responsible only for generic database execution through `DatabaseContracts`.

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

The existing cache-invalidation mechanism is retained for the current plugin lifecycle. Cache state
is independent of the former Protocol/Repository dispatch.

## Source structure

```text
Plugins/Database/MolgenDB/
└── src/
    ├── Filtering/             # optional filter/cache helpers
    ├── InternalData/          # database-oriented models used by existing cache state
    ├── GenericDatabase.rs     # only database execution implementation in the plugin
    └── lib.rs                 # plugin lifecycle and IPlugin implementation
```

SQL and domain transformations are provided by the respective application/infrastructure
adapters.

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
- Caches are process-local and are neither distributed nor durable.
- `Send` and `Sync` are implemented manually with `unsafe`.
- The dynamic boundary uses ABI-v1 `InstantiateV1` with an opaque instance handle, C-compatible function table, serialized byte buffers, explicit producer-side buffer deallocation, and panic containment. The internal Rust `IPlugin` trait does not cross the dynamic-library boundary. The host retains the plugin library for the complete runtime lifetime.

## Related documentation

- [ProcessTracker plugin](../../ProcessTracker/README.md)
- [VariantFilter plugin](../../VariantFilter/README.md)
- [Domain-neutral database plugin architecture](../../../docs/DATABASE_PLUGIN_ARCHITECTURE.md)
- [EZF-Backend plugin system](../../../README.md#plugin-system)
