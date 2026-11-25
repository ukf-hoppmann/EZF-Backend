# PatientMaster plugin

| Property | Current source value |
|---|---|
| Cargo package | `PatientMaster` |
| Package version | `0.5.4` |
| Plugin kind | `Domain` |
| Library type | `cdylib` |
| ABI | Plugin ABI V2 (`2`) |
| Manifest contract | version `9` |
| Manifest endpoints | 3 |

`PatientMaster` is the fachlicher Eigentümer of patient master-data behavior in this repository. It owns patient-list, patient-row-count and patient-persistence use cases, their patient-domain types, filter semantics, SQL adapter assets and endpoint contract. These use cases are implemented in the `Plugins/PatientMaster` plugin; they are not part of the generic `UseCases` crate.

## Responsibility boundary

- `Api` defines the plugin manifest, parses the neutral endpoint request, validates the patient-table/filter contract and maps use-case results to `PluginEndpointResponse` or `PluginEndpointError`.
- `Application` contains the three patient use cases and their source traits.
- `Entities` contains `PatientCore`, `Sex`, `Identifier` and the `WrapupPatient` request wrapper.
- `Adapters` implements the read and write ports using plugin-local SQL assets and `DatabaseContracts`.
- `PluginHost` supplies the database capability and owns plugin loading, endpoint routing and lifecycle.
- `UserApi` owns HTTP transport and authentication. The plugin receives the authenticated `PluginPrincipal` as part of `PluginEndpointRequest`.
- The current handlers use `principal.user_id` for patient-list and row-count queries, and `principal.username` for the persistence operation. The plugin does not perform identity-provider authentication itself.
- `MolgenDB` is the current DataSource implementation. PatientMaster does not import its Rust types or open an MSSQL connection itself.

## Request and data-flow diagram

```mermaid
flowchart TD
  HTTP[HTTP request] --> UA["UserApi<br/>manifest route + AuthorizeToken"]
  UA --> HOST["PluginHostInstance<br/>selected plugin runtime"]
  HOST --> PM["PatientMaster cdylib<br/>IPlugin::handle_endpoint"]
  PM --> API["Api<br/>query/body validation and response mapping"]
  API --> APP["Application<br/>patient list / row count / persist"]
  APP --> PORT["Patient source traits<br/>PatientListSource, PatientRowCountSource, PatientPersistenceSource"]
  PORT --> AD["Adapters<br/>MolgenPatientSource / row count / persistence"]
  AD --> SQL["Embedded SQL assets<br/>RustEmbed"]
  AD --> DC["DatabaseContracts<br/>Query / Execute"]
  DC --> DBHOST[PluginHost DataSource capability]
  DBHOST --> MDB[MolgenDB DataSource]
  MDB --> MSSQL[(Microsoft SQL Server)]
```

This is the source-level call direction. The `Molgen*` adapter name identifies the current database mapping; it does not create a direct Cargo dependency from PatientMaster to MolgenDB.

## Public endpoint manifest

`src/Api/mod.rs::manifest()` declares the following routes:

| Method | Path | Behavior | Input contract |
|---|---|---|---|
| GET | `/getTableRowCount` | Returns the filtered patient count. | Required `table=PATIENTS`; optional Base64-encoded `filter`. |
| GET | `/getPatientList` | Returns patient records and their identifiers. | Required `table=PATIENTS`; optional Base64-encoded `filter`. |
| POST | `/persistPatient` | Persists one patient and returns `204 No Content`. | JSON body deserialized by the handler as `WrapupPatient`. |

The GET contract exposes `table` and `filter` as direct URL query parameters (for example `?table=PATIENTS&filter=<base64>`). `table` is mandatory and the current implementation accepts only `PATIENTS` (case-insensitive). A supplied `filter` is Base64-decoded and deserialized as `FilterContracts::FilterRoot`; a missing filter means the default/empty filter. For compatibility, the handler also accepts the former legacy wrapper forms such as `?query=table%3DPATIENTS%26filter%3D...` (including historical outer wrapper names and an additional encoding layer).

The actual `persistPatient` handler expects the following shape:

```json
{
  "is_new": true,
  "patient_core": {
    "id": "00000000-0000-0000-0000-000000000001",
    "first_name": "Ada",
    "last_name": "Example",
    "primary_hospital_id": "hospital-id",
    "date_of_birth": "1980-01-01",
    "sex": "f"
  }
}
```

The `patient_core` object is `PatientCore`. The fields are `id`, `first_name`, `last_name`, `primary_hospital_id`, `date_of_birth`, `sex` and optional response-side `identifiers`. `identifiers` is marked `skip_deserializing`; it is populated by the patient-list read path rather than accepted from this persistence payload. The sex enum serializes as `u`, `m` or `f`.

## Important manifest/handler mismatch

The current manifest builder in `src/Api/mod.rs` calls `.request_body_description(...)` and `.request_body_example(...)` for `/persistPatient`; both describe a `LoadRequest { patient_ids: Vec<Uuid> }` payload. The executed handler does not deserialize that type: it deserializes `Entities::PatientWrapper::WrapupPatient` (`is_new` plus `patient_core`).

**For clients and tests, the handler's `WrapupPatient` shape above is the actual implementation behavior.** The manifest request-body description/example is stale and should be corrected in source before relying on generated OpenAPI examples. This README intentionally does not repeat the stale example as if it were executable.

## Domain and application model

```mermaid
flowchart LR
  A[Api handlers] --> L[get_patient_list_with]
  A --> C[get_patient_row_count_with]
  A --> P[persist_patient_with]
  L --> LS[PatientListSource]
  C --> CS[PatientRowCountSource]
  P --> PS[PatientPersistenceSource]
  LS --> LA[MolgenPatientSource]
  CS --> CA[MolgenPatientRowCountSource]
  PS --> PA[MolgenPatientPersistence]
  LA --> DB[DatabaseContracts]
  CA --> DB
  PA --> DB
```

| Application operation | Port | Current adapter |
|---|---|---|
| Patient list | `PatientListSource` | `Adapters::Reading::Molgen::MolgenPatientSource` |
| Patient row count | `PatientRowCountSource` | `Adapters::Reading::MolgenPatientRowCount::MolgenPatientRowCountSource` |
| Patient persistence | `PatientPersistenceSource` | `Adapters::Writing::MolgenPatientPersistence::MolgenPatientPersistence` |

The application functions receive the source trait explicitly (`get_patient_list_with`, `get_patient_row_count_with`, `persist_patient_with`). This keeps the use-case layer independent of Welds, Tiberius, SQL Server and the host implementation.

## Database adapter and SQL assets

The current plugin-local SQL assets are:

- `sql/patientRowResultData.sql` — patient row query;
- `sql/patientIdentifierListResultData.sql` — patient identifier query;
- `sql/patientRowCountResultData.sql` — patient count query;
- `sql/persist_patient.sql` — patient persistence statement.

The read adapter maps typed `DatabaseContracts::DatabaseRow` values into `PatientCore` and maps identifiers by patient UUID. Query parameters and declared result columns use `DatabaseContracts` types; the adapter does not consume MSSQL driver types. SQL assets are embedded at compile time with `rust-embed`.

At plugin load, `PatientMaster::on_load_with_host` stores the optional `PluginDatabaseCapability` from `PluginHostServices`. Endpoint handling is wrapped by `with_database_executor`. Read and write adapters then call the SDK's `execute_database_query` / `execute_database_statement` helpers, which route the neutral database request through the host to the selected `DataSource` plugin.

## Source layout

```text
Plugins/PatientMaster/
├── Cargo.toml
├── sql/
│   ├── patientRowResultData.sql
│   ├── patientIdentifierListResultData.sql
│   ├── patientRowCountResultData.sql
│   └── persist_patient.sql
└── src/
    ├── lib.rs                   # IPlugin, database capability, ABI export
    ├── Api/mod.rs               # Manifest, endpoint handler and validation
    ├── Application/
    │   ├── patient_list.rs
    │   ├── patient_row_count.rs
    │   └── persist_patient.rs
    ├── Entities/
    │   ├── PatientCore.rs
    │   ├── PatientWrapper.rs
    │   └── Errors.rs
    ├── Adapters/
    │   ├── Reading/
    │   └── Writing/
    └── Support/mod.rs           # RustEmbed SQL helper
```

## Build and tests

Run from the repository root:

```bash
cargo build -p PatientMaster --locked
cargo test -p PatientMaster --locked
```

The package builds as a platform-specific `cdylib`. The repository build scripts copy it to `deployment/{debug|release}/plugins/` with the other Domain plugins.

To inspect the library without starting the backend:

```bash
cargo build --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost -p PluginWorker --locked
cargo run --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost -- inspect ./target/debug/libPatientMaster.so
```

Adjust the dynamic-library suffix for the target platform. See [`../../Plugin-Platform/PluginTestHost/README.md`](../../Plugin-Platform/PluginTestHost/README.md) for JSON scenarios, database fixtures and live DataSource mode.

## Current ownership and contract invariants

- `PatientMaster` is the fachlicher Eigentümer of patient master-data read/write behavior. `ProcessTracker` and other plugins may consume patient identifiers but should not absorb this ownership.
- `PatientMaster` owns patient filtering at this API/use-case boundary and currently restricts row-count/list operations to the `PATIENTS` table.
- The plugin is `PluginKind::Domain`; it is not the database provider. The database implementation is selected by `PluginHostInstance` using the `DataSource` kind.
- ABI V2 (`2`), Plugin contract (`9`) and plugin package version (`0.5.4`) are separate version axes.
