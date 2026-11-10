# PatientMaster-Plugin

| Eigenschaft | Aktueller Quellstand |
|---|---|
| Cargo-Package | `PatientMaster` |
| Paketversion | `0.5.4` |
| Plugin-Typ | `Domain` |
| Bibliothekstyp | `cdylib` |
| ABI | Plugin ABI V2 (`2`) |
| Manifest-Vertrag | Version `9` |
| Manifest-Endpunkte | 3 |

`PatientMaster` ist der fachliche Eigentümer des Patientenstammdaten-Verhaltens in diesem Repository. Es besitzt die Use Cases für Patientenliste, Patientenzähler und Patientenpersistierung einschließlich Patientendomänen-Typen, Filtersemantik, SQL-Adapter-Assets und Endpoint-Vertrag. Diese Use Cases sind im Plugin `Plugins/PatientMaster` implementiert und nicht Bestandteil der generischen `UseCases`-Crate.

## Verantwortungsgrenze

- `Api` definiert das Plugin-Manifest, parst den neutralen Endpoint-Request, validiert Patienten-Tabellen-/Filtervertrag und bildet Use-Case-Ergebnisse auf `PluginEndpointResponse` oder `PluginEndpointError` ab.
- `Application` enthält die drei Patienten-Use-Cases und ihre Source-Traits.
- `Entities` enthält `PatientCore`, `Sex`, `Identifier` und den Request-Wrapper `WrapupPatient`.
- `Adapters` implementiert die Read-/Write-Ports mit pluginlokalen SQL-Assets und `DatabaseContracts`.
- `PluginHost` stellt die Database Capability bereit und besitzt Plugin-Laden, Endpoint-Routing und Lifecycle.
- `UserApi` besitzt HTTP-Transport und Authentifizierung. Das Plugin erhält den authentifizierten `PluginPrincipal` als Teil des `PluginEndpointRequest`.
- Die aktuellen Handler verwenden `principal.user_id` für Patientenlisten- und Row-Count-Abfragen sowie `principal.username` für die Persistenzoperation. Das Plugin führt selbst keine Identity-Provider-Authentifizierung aus.
- `MolgenDB` ist die aktuelle DataSource-Implementierung. PatientMaster importiert keine Rust-Typen von MolgenDB und öffnet keine MSSQL-Verbindung selbst.

## Request- und Datenfluss

```mermaid
flowchart TD
  HTTP[HTTP-Request] --> UA["UserApi<br/>Manifest-Route + AuthorizeToken"]
  UA --> HOST["PluginHostInstance<br/>ausgewählte Plugin-Runtime"]
  HOST --> PM["PatientMaster cdylib<br/>IPlugin::handle_endpoint"]
  PM --> API["Api<br/>Query-/Body-Validierung und Response-Mapping"]
  API --> APP["Application<br/>Patientenliste / Row Count / Persistierung"]
  APP --> PORT["Patient-Source-Traits<br/>PatientListSource, PatientRowCountSource, PatientPersistenceSource"]
  PORT --> AD["Adapters<br/>MolgenPatientSource / Row Count / Persistierung"]
  AD --> SQL["Eingebettete SQL-Assets<br/>RustEmbed"]
  AD --> DC["DatabaseContracts<br/>Query / Execute"]
  DC --> DBHOST[PluginHost DataSource-Capability]
  DBHOST --> MDB[MolgenDB DataSource]
  MDB --> MSSQL[(Microsoft SQL Server)]
```

Dies ist die Aufrufrichtung aus dem Quellcode. Der `Molgen*`-Adaptername identifiziert das aktuelle Datenbank-Mapping; er erzeugt keine direkte Cargo-Abhängigkeit von PatientMaster zu MolgenDB.

## Öffentliches Endpoint-Manifest

`src/Api/mod.rs::manifest()` deklariert die folgenden Routen:

| Methode | Pfad | Verhalten | Eingabevertrag |
|---|---|---|---|
| GET | `/getTableRowCount` | Liefert die gefilterte Anzahl der Patienten. | Verpflichtend `table=PATIENTS`; optionaler Base64-kodierter Parameter `filter`. |
| GET | `/getPatientList` | Liefert Patientendatensätze und ihre Identifier. | Verpflichtend `table=PATIENTS`; optionaler Base64-kodierter Parameter `filter`. |
| POST | `/persistPatient` | Persistiert einen Patienten und liefert `204 No Content`. | JSON-Body, den der Handler als `WrapupPatient` deserialisiert. |

Der GET-Vertrag stellt `table` und `filter` als direkte URL-Query-Parameter bereit (z. B. `?table=PATIENTS&filter=<base64>`). `table` ist verpflichtend und die aktuelle Implementierung akzeptiert ausschließlich `PATIENTS` (ohne Beachtung der Groß-/Kleinschreibung). Ein übergebener `filter` wird Base64-dekodiert und als `FilterContracts::FilterRoot` deserialisiert; ohne Filter wird der Default-/Leerfilter verwendet. Aus Kompatibilitätsgründen akzeptiert der Handler weiterhin frühere Wrapper-Formate, darunter `?query=table%3DPATIENTS%26filter%3D...`, historische äußere Parameternamen und eine zusätzliche URL-Kodierungsebene.

Der tatsächliche `persistPatient`-Handler erwartet folgende Struktur:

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

Das Objekt `patient_core` entspricht `PatientCore`. Seine Felder sind `id`, `first_name`, `last_name`, `primary_hospital_id`, `date_of_birth`, `sex` sowie die optionale Response-seitige Eigenschaft `identifiers`. `identifiers` ist mit `skip_deserializing` markiert; es wird im Leseweg der Patientenliste befüllt und nicht aus diesem Persistenz-Payload übernommen. Das Sex-Enum wird als `u`, `m` oder `f` serialisiert.

## Wichtige Abweichung zwischen Manifest und Handler

Der aktuelle Manifest-Builder in `src/Api/mod.rs` verwendet für `/persistPatient` `.request_body_description(...)` und `.request_body_example(...)`. Das Beispiel wird jedoch aus einem lokalen `LoadRequest { patient_ids: Vec<Uuid> }` erzeugt. Der tatsächlich ausgeführte Handler deserialisiert diesen Typ nicht, sondern `Entities::PatientWrapper::WrapupPatient` (`is_new` plus `patient_core`).

**Für Clients und Tests ist die oben gezeigte `WrapupPatient`-Struktur das tatsächliche Implementierungsverhalten.** Die Request-Body-Beschreibung und das Beispiel im Manifest sind veraltet und sollten vor Nutzung der generierten OpenAPI-Beispiele im Quellcode korrigiert werden. Diese README wiederholt das veraltete Beispiel nicht als ausführbaren Vertrag.

## Domänen- und Application-Modell

```mermaid
flowchart LR
  A[Api-Handler] --> L[get_patient_list_with]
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

| Application-Operation | Port | Aktueller Adapter |
|---|---|---|
| Patientenliste | `PatientListSource` | `Adapters::Reading::Molgen::MolgenPatientSource` |
| Patient Row Count | `PatientRowCountSource` | `Adapters::Reading::MolgenPatientRowCount::MolgenPatientRowCountSource` |
| Patientenpersistierung | `PatientPersistenceSource` | `Adapters::Writing::MolgenPatientPersistence::MolgenPatientPersistence` |

Die Application-Funktionen erhalten das Source-Trait explizit (`get_patient_list_with`, `get_patient_row_count_with`, `persist_patient_with`). Damit bleibt die Use-Case-Schicht unabhängig von Welds, Tiberius, SQL Server und der Host-Implementierung.

## Datenbankadapter und SQL-Assets

Die aktuellen pluginlokalen SQL-Assets:

- `sql/patientRowResultData.sql` — Patientenabfrage;
- `sql/patientIdentifierListResultData.sql` — Identifier-Abfrage;
- `sql/patientRowCountResultData.sql` — Zählerabfrage;
- `sql/persist_patient.sql` — Patientenpersistenz.

Der Read-Adapter bildet typisierte `DatabaseContracts::DatabaseRow`-Werte auf `PatientCore` ab und ordnet Identifier über die Patienten-UUID zu. Query-Parameter und deklarierte Ergebnis-Spalten verwenden `DatabaseContracts`-Typen; der Adapter verwendet keine MSSQL-Driver-Typen. SQL-Assets werden beim Build mit `rust-embed` eingebettet.

Beim Plugin-Load speichert `PatientMaster::on_load_with_host` die optionale `PluginDatabaseCapability` aus `PluginHostServices`. Das Endpoint-Handling wird mit `with_database_executor` umschlossen. Die Read-/Write-Adapter rufen anschließend die SDK-Helfer `execute_database_query` bzw. `execute_database_statement` auf. Diese leiten den neutralen Datenbank-Request über den Host an das ausgewählte `DataSource`-Plugin weiter.

## Quellstruktur

```text
Plugins/PatientMaster/
├── Cargo.toml
├── sql/
│   ├── patientRowResultData.sql
│   ├── patientIdentifierListResultData.sql
│   ├── patientRowCountResultData.sql
│   └── persist_patient.sql
└── src/
    ├── lib.rs                   # IPlugin, Database Capability, ABI-Export
    ├── Api/mod.rs               # Manifest, Endpoint-Handler und Validierung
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
    └── Support/mod.rs           # RustEmbed-SQL-Helper
```

## Build und Tests

Aus dem Repository-Root:

```bash
cargo build -p PatientMaster --locked
cargo test -p PatientMaster --locked
```

Das Package wird als betriebssystemspezifische `cdylib` gebaut. Die Repository-Build-Skripte kopieren es nach `deployment/{debug|release}/plugins/` neben die anderen Domain-Plugins.

Zum Inspizieren der Bibliothek ohne Backend-Start:

```bash
cargo build --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost -p PluginWorker --locked
cargo run --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost -- inspect ./target/debug/libPatientMaster.so
```

Die dynamische Bibliothekserweiterung ist plattformabhängig. JSON-Szenarien, Database Fixtures und der Live-DataSource-Modus sind in [`../../Plugin-Platform/PluginTestHost/README_DE.md`](../../Plugin-Platform/PluginTestHost/README_DE.md) beschrieben.

## Aktuelle Ownership- und Vertragsinvarianten

- `PatientMaster` ist der fachliche Eigentümer des Lese-/Schreibverhaltens der Patientenstammdaten. `ProcessTracker` und andere Plugins können Patienten-Identifier nutzen, sollen diese Ownership aber nicht übernehmen.
- `PatientMaster` besitzt die Filtersemantik an dieser API-/Use-Case-Grenze und beschränkt Row-Count-/Listenoperationen aktuell auf die Tabelle `PATIENTS`.
- Das Plugin hat `PluginKind::Domain` und ist nicht der Datenbankprovider. Die Datenbankimplementierung wird von `PluginHostInstance` anhand des Typs `DataSource` ausgewählt.
- ABI V2 (`2`), Plugin-Vertrag (`9`) und Paketversion des Plugins (`0.5.4`) sind getrennte Versionsachsen.
