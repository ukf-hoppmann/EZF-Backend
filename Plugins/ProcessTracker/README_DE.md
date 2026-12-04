# ProcessTracker-Plugin

| Eigenschaft | Aktueller Quellstand |
|---|---|
| Cargo-Package | `ProcessTracker` |
| Paketversion | `2.0.4` |
| Plugin-Typ | `Domain` |
| Bibliothekstyp | `cdylib` |
| ABI | Plugin ABI V2 (`2`) |
| Manifest-Vertrag | Version `12` |
| Manifest-Endpunkte | 15 (aus dem Plugin-Manifest registriert) |

`ProcessTracker` besitzt die fachliche Prozess-/Formularfunktionalität: Prozessvorlagen, Patientenprozessinstanzen, Formularbäume und -felder, prozessorientierte Patienten-Views, Dataset-Import/-Export sowie Formularpersistierung. Es ist ein Domain-Plugin, kein Rocket-Service und kein Datenbanktreiber-Plugin.

## Verantwortungsgrenze

- Das Plugin besitzt den Prozess-/Formular-Endpoint-Vertrag, die Endpoint-Validierung und das Mapping von Requests auf Use Cases.
- `Application` enthält Use-Case-Funktionen und Source-Traits (Ports).
- `Entities` enthält Prozess-, Formular-, Feld-, Erweiterungs- und View-Modelle.
- `Adapters` implementiert die Query-/Persistenz-Ports mit pluginlokalen SQL-Assets und `DatabaseContracts`.
- `PluginHost` verantwortet dynamisches Laden, Endpoint-Routing, Execution Admission und Lifecycle.
- `UserApi` verantwortet HTTP-Transport und den authentifizierten `PluginPrincipal` in `PluginEndpointRequest`.
- Das ausgewählte `DataSource`-Plugin (aktuell `MolgenDB`) besitzt die MSSQL-Verbindung. ProcessTracker erzeugt keinen MSSQL-Client und linkt nicht gegen die MolgenDB-Crate.

## Request- und Datenfluss

```mermaid
flowchart TD
  HTTP[HTTP-Request] --> UA["UserApi<br/>Route aus Manifest + AuthorizeToken"]
  UA --> HOST["PluginHostInstance<br/>Endpoint-Index und Executor"]
  HOST --> PTLIB["ProcessTracker cdylib<br/>IPlugin::handle_endpoint"]
  PTLIB --> API["Api<br/>Manifest, Parsing, Validierung, Response-Mapping"]
  API --> APP["Application<br/>Use Case + Source-Trait"]
  APP --> AD["Adapters<br/>Molgen-benannte Read-/Write-Adapter"]
  AD --> SQL["Eingebettete SQL-Assets<br/>RustEmbed"]
  AD --> DC["DatabaseContracts<br/>Query / Execute"]
  DC --> DBHOST[PluginHost DataSource-Capability]
  DBHOST --> MDB[MolgenDB DataSource]
  MDB --> MSSQL[(Microsoft SQL Server)]
```

Die `Molgen*`-Namen der Adapter beschreiben die aktuelle SQL-/DataSource-Implementierung. Die Grenze zum Host besteht weiterhin aus dem neutralen Request-/Response-Modell von `DatabaseContracts`. Ein Wechsel der DataSource-Implementierung sollte keine Abhängigkeit von deren Rust-Typen im ProcessTracker erfordern.

## Öffentliches Endpoint-Manifest

Das Manifest wird in `src/Api/manifest.rs` durch `manifest()` erzeugt. `PluginHost` und `UserApi` verwenden es, um die tatsächlichen Rocket-Routen und OpenAPI-Einträge aufzubauen.

| Methode | Pfad | Vertragsbeschreibung |
|---|---|---|
| GET | `/getTreeByProcessId` | Liefert anhand der Prozessdefinitions-UUID (`pid`) genau ein rekursives JSON-Objekt der Prozessvorlage mit `current_step`, Aktiv-Flags für Prozess/Formular/Feld, Formular- und Feldreihenfolge, Feldtypen, `field_options`, `enum_options` (einschließlich Options-IDs, Bezeichnungen, Positionen und Aktiv-Flags) sowie verschachtelten Unterformular-Definitionen. Jedes Feld enthält `field_type`, auch Felder vom Typ `FORM`; die Beziehung wird zusätzlich durch `child_form_id` und `child_forms` dargestellt. `child_formvalue_label`-Optionen enthalten sowohl das `active`-Flag der Optionsdefinition als auch die Liste der Child-Field-IDs unter `value.active`. Die patientenbezogenen Schlüssel `form_value_id` und `parent_form_value_id` werden vollständig weggelassen. Es enthält keine patientenbezogenen Prozesswert- oder Feldwertdaten. Der optionale Parameter `includeInactives` (Standard `false`) berücksichtigt den jeweils neuesten Stand der Prozess-, Formular-, Feld- und Beziehungsdefinitionen, auch wenn diese inaktiv sind. |
| GET | `/getTreeByProcessValueId` | Liefert anhand der Prozesswert-UUID (`pid`) ein einzelnes JSON-Objekt für genau eine Prozessinstanz mit `process_value_id`, `process_name`, `current_step` und den Wurzelformularen (`form_id`, `form_label`, `form_position`, `form_value_id`). Ein Formular enthält `form_fields` nur dann, wenn es mindestens ein tatsächlich instanziiertes Unterformular besitzt. Diese Unterformulare werden dem zugehörigen Feld zugeordnet und nach derselben Regel rekursiv aufgebaut. Unterformulare enthalten ihre eigene `form_value_id` und die direkte `parent_form_value_id`; bei Wurzelformularen entfällt der Parent-Schlüssel. Formulare ohne Unterformularinstanzen bleiben flach. `process_id`, `form_name` und `field_name` gehören nicht zu dieser Response. |
| GET | `/getProcessListById` | Listet Prozessvorlagen oder Patientenprozesse. `template` ist erforderlich; `pid` ist bei `template=false` erforderlich; das optionale `includeInactives` gilt für Vorlagenlisten. |
| GET | `/getProcessById` | Liest eine Prozessvorlage oder Prozessinstanz. `template` und `pid` sind erforderlich; `includeInactives` gilt für Vorlagenabfragen. |
| GET | `/getFormById` | Liest eine Vorlagen- oder Prozessform. `template`, `pid` und `fid` sind erforderlich; das optionale `includeInactives` gilt für Vorlagenabfragen. |
| GET | `/getRecursiveFormById` | Liest rekursive Unterformulare anhand der Prozesswert-UUID `pid`. Erfordert `pid`, `fid` und `pfvid`; das optionale `cfvid` schränkt den Child-Form-Wert ein. |
| GET | `/getFieldExtension` | Liest dynamische Feld-Erweiterungswerte. Query-Felder: `formid`, `fieldid`, `optionnames` und optional `formvalueid`. |
| GET | `/getViewByProcessIdRowCount` | Zählt Zeilen der prozessorientierten View. Query-Felder: `table`, `pid` und optional Base64-kodiertes Filter-JSON. |
| GET | `/getViewByProcessId` | Liest die prozessorientierte Patienten-View. Query-Felder: `table`, `pid` und optional Base64-kodiertes Filter-JSON. |
| POST | `/persistProcessTemplate` | Deserialisiert ein JSON-Array von Prozessvorlagen und persistiert es. Erfolg: `204 No Content`. |
| POST | `/persistProcessForm` | Deserialisiert Prozess-/Patienten-IDs und ein Formular-Payload und persistiert es. Erfolg: `204 No Content`. |
| POST | `/persistRecursiveProcessForm` | Deserialisiert Prozess-/Patienten-IDs und ein rekursives Unterformular und persistiert es. Erfolg: `204 No Content`. |
| POST | `/setProcessValueActiveState` | Aktiviert oder deaktiviert einen einzelnen `process_values`-Datensatz. Request: `process_value_id` und `active`; bei Reaktivierung wird der jüngste inaktive Datensatz im intern aus der übergebenen ID aufgelösten Prozess-/Patientenkontext aktiviert. Die Response enthält die tatsächlich aktivierte ID. |
| GET | `/exportDataset` | Exportiert Prozess-Datasets; `path` ist verpflichtend, `template` ist optional (Default `false`) und `contractVersion` ist optional (Default `1`). |
| POST | `/importDataset` | Importiert Base64-kodierte JSON-Dataset-Daten; `data` ist verpflichtend, `template` ist optional (Default `false`) und `contractVersion` ist optional (Default `1`). Die Nutzdaten werden als Query-Parameter und nicht als JSON-Request-Body übertragen. |

Das Manifest stellt die Business-Felder als direkte URL-Query-Parameter bereit und entspricht damit dem Handler-Verhalten. Auch die beiden Tree-Endpunkte verwenden direkte Query-Parameter (`pid` sowie beim Prozessdefinitionsbaum das optionale `includeInactives`). Bei `getProcessListById` ist `pid` nur für Patientenprozesslisten (`template=false`) erforderlich; bei Vorlagenlisten (`template=true`) wird es weggelassen. Aus Gründen der Rückwärtskompatibilität akzeptieren die Handler weiterhin frühere Wrapper-Formate mit beliebigem äußerem Parameternamen und zusätzlicher URL-Kodierung. Query-Werte behalten ihre ursprüngliche Groß-/Kleinschreibung (insbesondere Dateisystempfade und Feld-Optionsnamen); Parameternamen werden ohne Beachtung der Groß-/Kleinschreibung erkannt. `importDataset` verwendet Query-Parameter und liest keinen Request-Body. Beide Dataset-Endpunkte verwenden den anwendungsbezogenen Vertrag `ProcessDatasetContracts::DatasetTransferContract` in Version `1`. Backend-Aufrufe senden `contractVersion=1`; ältere Aufrufer dürfen den Parameter weglassen und werden als Version 1 behandelt. Ungültige oder nicht unterstützte Versionswerte werden mit HTTP 400 abgewiesen. Die erfolgreichen Antworten bleiben numerische JSON-Werte (Anzahl importierter Zeilen bzw. exportierter Dateien).

### Readiness beim API-Startup

Beim Backend-Startup wird keine feste Liste erforderlicher ProcessTracker-Routen gepflegt. `UserApi` wertet den aktiven Domain-API-Snapshot der `PluginHostInstance` aus: Er enthält die aktiven Endpoint-Registrierungen, fehlende Route-Registrierungen werden erkannt und der Zustand der Plugin-Eigentümer dieser Endpoints wird geprüft. Die API-Startup-Readiness setzt einen nicht leeren Snapshot, keine fehlenden Route-Registrierungen und gesunde Eigentümer für die aktiven Domain-API-Endpunkte voraus.

Die 15 Routen im ProcessTracker-Manifest werden daher nicht zusätzlich in einer ProcessTracker-spezifischen Startup-Required-Liste geführt. Beide Tree-Endpunkte sind separat registriert und gehen als Teil des aktiven Domain-API-Snapshots in die Readiness ein.

## Schichten und Quellstruktur

```text
Plugins/ProcessTracker/
├── Cargo.toml
├── sql/                         # Eingebettete Query- und Persistenz-Skripte
└── src/
    ├── lib.rs                   # IPlugin, Host-Capability, ABI-Export
    ├── Api/
    │   ├── mod.rs               # API-Einstieg und stabiler Endpoint-ID-Dispatch
    │   ├── common.rs            # Gemeinsames Query-Parsing, Validierung und Response-Helper
    │   ├── manifest.rs          # Plugin-Manifest und veröffentlichte Request-Beispiele
    │   ├── handlers/            # Nach Verantwortlichkeit gruppierte Endpoint-Handler
    │   │   ├── trees.rs
    │   │   ├── processes.rs
    │   │   ├── forms.rs
    │   │   ├── views.rs
    │   │   ├── datasets.rs
    │   │   └── persistence.rs
    │   └── tests.rs             # API-Vertrags- und Verhaltenstests
    ├── Application/             # Use Cases und Source-Traits
    ├── Entities/                # Prozess-, Formular-, Feld- und View-Modelle
    ├── Adapters/
    │   ├── Reading/             # Query-seitige Datenbankadapter
    │   └── Writing/             # Persistenz- und Dataset-Import-Adapter
    └── Support/mod.rs           # Pluginlokaler RustEmbed-SQL-Helper
```

Die Application-Module sind nach Use Cases getrennt: `process_tree`, `process_templates`, `patient_processes`, `form_lists`, `form_fields`, `recursive_form_fields`, `field_extensions`, `process_view`, `view_row_count`, `dataset_export`, `dataset_import`, `persist_process_template`, `persist_process_form`, `persist_recursive_process_form` und `set_process_value_active_state`.

Die Read-Adapter umfassen Prozessbaum-, Formularbaum-, Prozess-View-, View-Row-, Feld- und Formularfeld-Operationen. Die Write-Adapter decken Dataset-Import, Prozessvorlagenpersistierung, Formularpersistierung und rekursive Formularpersistierung ab. SQL wird über `rust-embed` aus `sql/` eingebettet; das Plugin muss SQL-Quelldateien zur Laufzeit nicht separat lesen.

## Datenbankzugriff

Bei `IPlugin::on_load_with_host` speichert ProcessTracker die optionale `PluginDatabaseCapability` aus `PluginHostServices`. Die Endpoint-Ausführung wird mit `PluginContracts::ApiContract::with_database_executor` umschlossen. Adapter bauen `DatabaseRequest::Query`- oder `DatabaseRequest::Execute`-Werte und rufen die SDK-Datenbankhelfer auf.

Kein `MssqlClient`, Welds-Typ, Tiberius-Typ oder konkretes MolgenDB-Symbol überschreitet die Plugin-Grenze. Der Host löst das einzige geladene `DataSource`-Plugin auf und leitet den neutralen Request weiter. Eine fehlende oder mehrdeutige DataSource führt zu einem expliziten Fehler der Database Capability.
Read-Handler übergeben `request.principal.user_id` an ihre Use Cases. Dataset-Import/-Export und die Prozess-/Formular-Persistenzhandler verwenden `request.principal.username` zur Attribution der Schreiboperationen. Die Authentifizierung selbst bleibt Aufgabe von `UserApi` und dessen Request-Guard.

## Build und Tests

Aus dem Repository-Root:

```bash
cargo build -p ProcessTracker --locked
cargo test -p ProcessTracker --locked
```

Das Package baut eine betriebssystemspezifische dynamische Bibliothek (`cdylib`). Die Repository-Build-Skripte legen sie direkt unter `deployment/{debug|release}/plugins/` neben den anderen Domain-Plugins ab.

Für einen isolierten Test ohne Start von `BackendSrv` den Testhost und Worker bauen und die erzeugte Bibliothek verwenden:

```bash
cargo build --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost -p PluginWorker --locked
cargo run --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost -- inspect ./target/debug/libProcessTracker.so
```

Die Bibliothekserweiterung ist plattformabhängig (`.so`, `.dylib` oder `.dll`). Szenario- und Live-Datenbankoptionen sind in [`../../Plugin-Platform/PluginTestHost/README_DE.md`](../../Plugin-Platform/PluginTestHost/README_DE.md) beschrieben.

## Vertragsdetails, die synchron bleiben müssen

- Die aktuelle Paketversion ist `2.0.4`; der logische Manifest-Vertrag hat SDK-Version `12`; die binäre ABI bleibt Version `2`.
- `GET /exportDataset` deklariert `path` verpflichtend und `template` sowie `contractVersion` optional. `POST /importDataset` deklariert `data` verpflichtend und `template` sowie `contractVersion` optional; ein Request-Body wird nicht verarbeitet. Beide verwenden den anwendungsbezogenen Vertrag `ProcessDatasetContracts::DatasetTransferContract` Version `1`.
- `GET /getTreeByProcessId` und `GET /getTreeByProcessValueId` sind getrennte Manifest-Routen. Die Readiness wird über den aktiven Domain-API-Snapshot und nicht über eine fest codierte ProcessTracker-Routenliste ermittelt.
- ProcessTracker ist der fachliche Eigentümer des Prozess-/Formular-Trackings. Er verwendet Patientenidentität über IDs/Principal-Daten, übernimmt aber nicht die fachliche Ownership der Patientenstammdaten.
