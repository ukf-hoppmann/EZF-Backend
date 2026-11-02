# MolgenDB DataSource plugin

| Property | Current source value |
|---|---|
| Cargo package | `MolgenDB` |
| Package version | `2.1.0` |
| Plugin kind | `DataSource` |
| Library type | `cdylib` |
| ABI | Plugin ABI V2 (`2`) |
| Manifest contract | version `8` |
| HTTP endpoints | 0 |
| Concrete database | Microsoft SQL Server |

`MolgenDB` is the current database-provider plugin. It implements the database-neutral `DatabaseContracts` capability using a plugin-local MSSQL connection/pool implementation. It is not a Domain plugin and does not publish REST endpoints.

## Architectural responsibility

- `DatabaseContracts` defines the portable request, response, value and error types.
- `PluginHostInstance` selects the loaded plugin whose manifest kind is `DataSource` and brokers domain-plugin database requests to it.
- `MolgenDB::execute_database` receives a `DatabaseRequest` and dispatches `Query` or `Execute` work.
- `GenericDatabase` binds typed parameters, executes SQL, decodes declared result columns and returns typed `DatabaseResponse` values.
- `database::connector` owns the MSSQL-specific client/pool lifecycle.
- `welds`, `welds-connections` and `tiberius` are implementation dependencies and do not cross the plugin boundary.
- `sqlx` is also declared in `Cargo.toml`, but the current `src/` implementation does not reference it; it is not part of the active connector path described here.

## Data-source call path

```mermaid
flowchart TD
  DOMAIN[PatientMaster / ProcessTracker / VariantFilter] --> CONTRACT["DatabaseContracts<br/>DatabaseRequest"]
  CONTRACT --> CAP["PluginContracts database capability<br/>ABI V2 callback"]
  CAP --> HOST["PluginHostInstance<br/>per-host DataSource selection"]
  HOST --> DS["MolgenDB IPlugin<br/>execute_database"]
  DS --> GEN["GenericDatabase<br/>parameter binding and result decoding"]
  GEN --> CON["database::connector<br/>MssqlClient pool"]
  CON --> LIB[Welds / Welds Connections / Tiberius]
  LIB --> DB[(Microsoft SQL Server)]
```

Domain plugins do not call MolgenDB by name and do not create a database client. They issue neutral `DatabaseContracts` requests through the host-supplied capability. The current `PluginHostInstance` selection succeeds only when exactly one DataSource is registered; no DataSource or multiple DataSources is an explicit error.

## Plugin lifecycle and connection timing

`MolgenDb::on_load_with_host` performs the following work:

1. Receives the plugin-specific directory through `PluginHostServices`.
2. Reads `config.json` from that directory and parses the plugin-local `Config`.
3. Resolves the path to the configured placeholder INI file relative to the plugin directory.
4. Creates a Tokio multi-thread runtime and marks the plugin loaded.

**It does not establish the SQL Server pool during `on_load_with_host`.** The connector is created lazily by `establish_connector` when the first database request is executed. It creates a `MssqlClient` with the configured `max_poolsize`, checks the connection with `SELECT 1`, and stores a clone in a plugin-library-local `OnceLock`/`Mutex` state. Subsequent requests reuse that client/pool state.

During `on_unload`, MolgenDB removes the connector state and drops its Tokio runtime. The host is responsible for quiescing active plugin calls before invoking unload, so the runtime is not dropped while a plugin operation is still executing.

The connector state is a static inside the loaded MolgenDB library, not a separately keyed pool per `PluginHostInstance`. Do not infer per-host pool isolation from the host's otherwise per-instance plugin registry.

## Configuration files and placeholders

The deployed directory must keep these files together:

```text
plugins/
└── database/
    └── MolgenDB/
        ├── libMolgenDB.<so|dylib|dll>
        ├── config.json
        └── database.ini
```

The checked-in `config.json` is a template. Values can contain `{PLACEHOLDER}` tokens resolved from `database.ini`. The currently recognized token names are:

| Token | Config field |
|---|---|
| `USERNAME` | `user` |
| `PASSWORD` | `password` |
| `DBSERVER` | `dbserver` |
| `DATABASENAME` | `database_name` |

The INI parser in `database::config::resolve_placeholder` looks for a line containing `TOKEN|value` and substitutes the token in the configured string. It does not parse a general INI section/key format.

### Current configuration field usage

| `config.json` field | Current implementation behavior |
|---|---|
| `tls` | Maps `0`, `1`, `2`, `3` to the Tiberius encryption modes `Off`, `On`, `NotSupported`, `Required`; other values fail. |
| `auth_type` | Supports `auto`, `serverauth` and `ntlm` (case-insensitive). `auto` tries SQL Server authentication first, then NTLM. |
| `user`, `password` | Placeholder-resolved credentials passed to the selected authentication method. |
| `dbserver`, `port`, `database_name` | Placeholder-resolved host/database and configured port; an empty port defaults to `1433`. |
| `placeholderinifile` | Resolved relative to the plugin directory received from host services. |
| `max_poolsize` | Passed to `MssqlClient::new` as pool size. |
| `connection_string` | Deserialized and retained in `Config`, but not used by the current connector creation path. |
| `limitation` | Deserialized and retained in `Config`, but not used by the current connector path. |
| `max_connection_trials` | Deserialized and retained in `Config`, but not used by the current connector path. Connection attempts are currently driven by `auth_type` choices, not this field. |

The source template currently sets `port` to `1433`, `tls` to `2`, `auth_type` to `auto`, and `max_poolsize` to `10`. These are template defaults, not recommendations for every environment. Do not place actual credentials in documentation or commit-local examples.

## Database request contract

`GenericDatabase::execute` supports the two `DatabaseRequest` variants:

### Query

`QueryRequest` contains:

- SQL `statement`;
- typed `parameters` (`DatabaseParameter` / `DatabaseValue`);
- ordered/declared result `columns` (`ResultColumn` with `DatabaseType`).

MolgenDB begins a transaction, binds parameters, fetches rows, decodes only the declared result columns into typed `DatabaseValue`s and commits. Decode or query failures are returned as categorized `DatabaseError`s; failed decode paths attempt rollback.

### Execute

`ExecuteRequest` contains an SQL statement and typed parameters. MolgenDB executes the statement in a transaction and returns `ExecutionResult { rows_affected }` after commit.

The contract supports `Bool`, `I16`, `I32`, `I64`, `F32`, `F64`, `Text`, `Bytes`, `Uuid`, `Date`, `Time` and `DateTime`, including typed null values. Driver-specific `MssqlClient`, Welds rows and Tiberius types remain inside MolgenDB.

## Error and timing behavior

Database failures are mapped to `DatabaseErrorKind`: `Unsupported`, `InvalidRequest`, `Connection`, `Query` or `Decode`. Empty SQL statements are rejected as invalid requests. The plugin logs operation duration and categorized errors. When `EZF_DB_TIMING` is enabled, it additionally emits `DB_QUERY_TIMING` stage measurements for parameter binding, transaction begin, SQL execution, decoding and commit/rollback where applicable.

`MolgenDB_TIMING` logs whether the `EZF_DB_TIMING` switch was enabled when the plugin was loaded. The timing switch is read once per relevant component through a local `OnceLock`.

## Build and tests

From the repository root:

```bash
cargo build -p MolgenDB --locked
cargo test -p MolgenDB --locked
```

The package builds as a platform-specific `cdylib`. The current build scripts place it under `deployment/{debug|release}/plugins/database/MolgenDB/` and copy `config.json` plus `database.ini` into the same directory.

The plugin's config/placeholder tests can run without a live SQL Server. Backend integration/readiness tests that load the deployed MolgenDB library and issue SQL require a reachable database and the matching plugin-local configuration.

## Source layout

```text
Plugins/Database/MolgenDB/
├── Cargo.toml
├── build.rs
├── config.json
├── database.ini
└── src/
    ├── lib.rs                 # IPlugin DataSource entry and lifecycle
    ├── GenericDatabase.rs     # neutral Query/Execute implementation
    ├── database/
    │   ├── config.rs          # config parsing and placeholder resolution
    │   ├── connector.rs       # MSSQL pool/client setup and teardown
    │   └── mod.rs
    └── tests/mod.rs
```

`GenericDatabase` and `database::connector` are deliberately inside the DataSource plugin. Domain-plugin SQL, business mapping and filter semantics remain in the Domain plugins that own those capabilities.
