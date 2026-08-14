# Onkostar plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../../README.md)

`Onkostar` is a MySQL-backed database plugin for reading Onkostar patient identifiers. In the current active path it builds a `CoreDataRepository` whose `PatientCore.primary_hospital_id` values are populated from the Onkostar PIZ list.

## Status

| Property                                    | Value                                      |
| ------------------------------------------- | ------------------------------------------ |
| Cargo package                               | `Onkostar`                                 |
| Package version                             | `3.0.16`                                   |
| Plugin kind                                 | database/data-source plugin                |
| Library type                                | Rust `cdylib`                              |
| Runtime name                                | `OnkoStar` as produced by `KindOfDatabase` |
| Database                                    | MySQL/MariaDB-compatible path              |
| Active operation                            | Load only                                  |
| Active repository                           | `COREDATAREPO` only                        |
| Selected by current ProcessTracker builders | no                                         |

The plugin is built and staged, but the checked-in ProcessTracker protocol builders always select `MolgenDB`. Onkostar therefore needs a dedicated caller or new protocol mapping before it becomes part of a normal API request.

## Active data flow

```mermaid
sequenceDiagram
    autonumber
    participant Caller as Caller with database Protocol
    participant O as Onkostar
    participant DB as MySQL
    participant P as PatientReader
    participant R as CoreDataRepository

    Caller->>O: domainSetup(protocol)
    Caller->>O: apply(user)
    O->>DB: use connector created during on_load()
    O->>P: loadPizList(limitation)
    P->>DB: Pizlist.sql + optional time/ID filters
    DB-->>P: patient identifiers
    P-->>O: serialized Patients structure
    O->>R: PatientCore.primary_hospital_id per PIZ
    O-->>Caller: LoadResponse
```

`on_load()` reads `config.json`, resolves `database.ini`, and immediately attempts to establish the MySQL connector. Loading fails when the connection cannot be created.

`domainSetup()` converts the protocol into a database request. `apply()` supports `KindOfOperation::Load`; other operations currently call `unimplemented!()`.

## Configuration

Expected runtime layout:

```text
deployment/<profile>/plugins/database/Onkostar/
├── libOnkostar.<ext>
├── config.json
├── database.ini
└── timestamp.json             # created/used by the patient-reader flow
```

Sanitized `config.json` example:

```json
{
  "database": "mysql",
  "ssl": "?ssl_mode=required",
  "user": "{USERNAME}",
  "password": "{PASSWORD}",
  "dbserver": "{DBSERVER}",
  "port": "3306",
  "database_name": "{DATABASENAME}",
  "connection_string": null,
  "placeholderinifile": "database.ini",
  "limitation": 200,
  "max_connection_trials": 3,
  "max_poolsize": 10
}
```

Sanitized `database.ini` format:

```text
USERNAME|service_account
PASSWORD|replace-at-runtime
DBSERVER|mysql.example.org
DATABASENAME|onkostar
```

Do not commit this file. Prefer a runtime-mounted secret with restrictive permissions and a least-privilege read-only database account for the current plugin behavior.

## SQL and timestamp behavior

`sqlscripts/Pizlist.sql` builds a PIZ list from patient, procedure, consent, and tumor-conference data. It contains placeholders for an optional where clause and limit. Additional embedded snippets support filters based on:

- patient ID;
- created timestamp;
- changed timestamp;
- created-or-changed ranges;
- row limitation.

`PatientReader` uses `timestamp.json` in the plugin runtime directory to coordinate incremental reads. The current active `LoadResponse` calls `loadPizList(config.limitation, None, connector)` and converts returned identifiers into `PatientCore` entries.

## JSON schema and inactive code paths

`schemes/dbclinicalcore.json` defines a larger clinical JSON structure, and transformation code contains validation helpers for it. Most of the full per-patient payload construction is commented out or not called by the active `LoadResponse`. The operational behavior documented here is therefore the PIZ-list-to-`PatientCore` path, not a complete clinical-data export.

## Build and staging

```bash
cargo check -p Onkostar --all-targets
cargo build -p Onkostar
cargo build -p Onkostar --release
```

`make.sh` stages the library and both configuration files under the database plugin directory. The build requires the MySQL/MariaDB native development/runtime libraries needed by Diesel, SQLx, and the embedded connection crates.

## Testing

No dedicated Onkostar tests are present in the uploaded source tree. Add tests for:

- configuration parsing and connection failure behavior;
- SQL placeholder generation;
- timestamp-file handling;
- PIZ-list transformation;
- empty and malformed query results;
- concurrent requests;
- unsupported repository and save operations returning typed errors rather than panicking.

Live integration tests must use a disposable or dedicated non-production Onkostar database.

## Known limitations and safety notes

- No current `function_modules`/ProcessTracker path selects Onkostar.
- Only `Load` and `COREDATAREPO` are implemented; other operations or repositories use `unimplemented!()` and can panic.
- The active response returns only patient identifiers, not the full schema-defined clinical payload.
- Connector setup uses several `unwrap()` calls for paths and configuration parsing.
- `apply()` converts a shared connector reference from `*const` to `*mut` with `unsafe`. Concurrent mutation safety is not demonstrated; serialize access or redesign connector ownership before production use.
- `Send` and `Sync` are implemented manually with `unsafe`.
- The current loader does not retain the dynamic-library handle, and Rust trait objects do not provide a stable cross-compiler ABI.
- Any real database secrets present in the archive or Git history must be rotated.

## Source layout

```text
Plugins/Database/Onkostar/
├── Cargo.toml
├── build.rs
├── config.json
├── database.ini
├── schemes/
│   └── dbclinicalcore.json
├── sqlscripts/
└── src/
    ├── DataAccess/
    ├── InternalData/
    ├── LoadResponse.rs
    └── lib.rs
```

## Related documentation

- [ProcessTracker plugin](../../ProcessTracker/README.md)
- [MolgenDB plugin](../MolgenDB/README.md)
- [EZF-Backend plugin system](../../../README.md#plugin-system)
