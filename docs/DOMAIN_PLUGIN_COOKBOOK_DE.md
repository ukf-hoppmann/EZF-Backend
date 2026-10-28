## Domain-Plugin-Kochbuch

Dieses Kochbuch ist das praktische End-to-End-Rezept, um in `EZF-Backend` ein neues **Domain-Plugin von Grund auf** zu erstellen. Die Anleitung ist bewusst als Folge konkreter Implementierungsschritte aufgebaut, damit auch ein Entwickler ohne bisherige Erfahrung mit dem Plugin-Framework vom ersten REST-API-Gedanken bis zum getesteten und ladbaren Applikations-Plugin folgen kann.

Die Beispiele verwenden ein fiktives Plugin namens `CaseNotes`. Der Name ist nur ein Beispiel und wird bei einem echten Fachbereich durch den tatsächlichen Namen ersetzt.

### Zielarchitektur

Eine neue Fachfunktion sollte normalerweise diesem Weg folgen:

```text
HTTP Request
    |
    v
UserApi / Dynamic-Route-Bridge
    |
    |  Auth + Authorization + Request-Limits
    v
PluginHost
    |
    |  ABI V2 + Timeout + Cancellation + Runtime-Gate
    v
Domain-Plugin
    |
    +--> Api           REST Request/Response Mapping
    |
    +--> Application   Use Case / Business Orchestration
    |
    +--> Domain        Fachregeln und Domänentypen
    |
    +--> Adapters      Ports zu externen Systemen
    |       |
    |       v
    |   DatabaseContracts
    |       |
    |       v
    |   MolgenDB / anderes DataSource-Plugin
    |
    v
PluginEndpointResponse
```

Die wichtigste Regel der gesamten Architektur lautet:

> **Das Domain-Plugin besitzt das Fachverhalten. Das DataSource-Plugin besitzt die Datenbanktechnik. `UserApi` besitzt HTTP-/Security-Infrastruktur. `PluginHost` besitzt Dynamic-Library-Lifecycle und Ausführungssicherheit.**

Ein Domain-Plugin soll daher keine Rocket-Routen selbst registrieren, keine konkrete MSSQL-Connection-Factory einbetten und keine Business-Regeln in sein Endpoint-Manifest legen.

### Schritt 1 — Mit der Fachfunktion beginnen, nicht mit Rust

Beschreibe die Fähigkeit zunächst in einem Satz:

```text
CaseNotes erlaubt authentifizierten Benutzern, die Zusammenfassung eines Falls
zu lesen und eine Notiz an diesen Fall anzulegen.
```

Dann definiere die Use Cases vor dem Anlegen von Dateien:

| Use Case | Eingabe | Ausgabe | Seiteneffekt |
| --- | --- | --- | --- |
| `get_case_summary` | `case_id` | `CaseSummary` | keiner |
| `create_case_note` | `case_id`, Notiztext | `CaseNote` | Datenbankschreibzugriff |

Beantworte an dieser Stelle vier Fragen:

1. Was ist die eigentliche Fachoperation?
2. Welche Eingaben sind Pflicht, welche optional?
3. Welche Invarianten müssen immer gelten?
4. Welche externen Abhängigkeiten werden benötigt?

Aus diesen Antworten entstehen Domain- und Application-Schicht. Die REST API ist nur ein Delivery-Mechanismus für diese Use Cases.

### Schritt 2 — REST-API-Vertrag definieren

Definiere die API, bevor die Implementierung geschrieben wird.

Für das Beispiel:

| Methode | Pfad | Endpoint-ID | Request | Response |
| --- | --- | --- | --- | --- |
| GET | `/getCaseSummary` | `get-case-summary` | Query `caseId` | JSON `CaseSummary` |
| POST | `/createCaseNote` | `create-case-note` | JSON Body | JSON `CaseNote` |

Die HTTP-Semantik wird explizit festgelegt:

```text
GET  /getCaseSummary?caseId=<UUID>
POST /createCaseNote
```

Beispiel-Request:

```json
{
  "case_id": "11111111-1111-1111-1111-111111111111",
  "text": "Follow-up appointment requested."
}
```

Beispiel-Response:

```json
{
  "case_id": "11111111-1111-1111-1111-111111111111",
  "note_id": "22222222-2222-2222-2222-222222222222",
  "text": "Follow-up appointment requested."
}
```

Auch Fehler werden gleichzeitig definiert. Ein sinnvoller Mindestumfang ist:

| HTTP-Status | Bedeutung |
| ---: | --- |
| `400` | fehlerhafte oder ungültige Eingabe |
| `401` | nicht authentifiziert; normalerweise Aufgabe von `UserApi` |
| `403` | nicht autorisiert; normalerweise `UserApi`/UMA |
| `404` | Fachobjekt nicht vorhanden |
| `409` | fachlicher Konflikt, falls relevant |
| `500` | unerwarteter Plugin-/Serverfehler |

Kein eigenes REST-Framework im Plugin erfinden. Das Framework stellt bereits `PluginEndpointRequest` und `PluginEndpointResponse` bereit.

### Schritt 3 — Plugin-Crate anlegen

Erzeuge das Verzeichnis:

```text
Plugins/CaseNotes/
```

Im Root-`Cargo.toml` wird es als Workspace-Member eingetragen:

```toml
[workspace]
members = [
    # ...bestehende Members...
    "Plugins/CaseNotes",
]
```

Startpunkt für das `Cargo.toml`:

```toml
[package]
name = "CaseNotes"
version = "0.1.0"
edition = "2024"
license = "MIT OR Apache-2.0"
description = "Case notes domain plugin"

[dependencies]
DatabaseContracts = { path = "../../DatabaseContracts" }
PluginContracts = { path = "../../PluginContracts" }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
uuid = { version = "1", features = ["serde", "v4"] }

[lib]
crate-type = ["cdylib"]
```

`rlib` kann zusätzlich sinnvoll sein, wenn In-Process-Tests die Library direkt als normales Rust-Crate importieren sollen; `VariantFilter` verwendet aktuell diese Variante.

### Schritt 4 — Die Schichten des Projekts anlegen

Eine geeignete Struktur ist:

```text
Plugins/CaseNotes/
├── Cargo.toml
├── README.md
├── README_DE.md
├── src/
│   ├── lib.rs
│   ├── Api/
│   │   └── mod.rs
│   ├── Application/
│   │   ├── mod.rs
│   │   ├── case_summary.rs
│   │   └── case_notes.rs
│   ├── Domain/
│   │   ├── mod.rs
│   │   └── case.rs
│   ├── Adapters/
│   │   ├── mod.rs
│   │   └── Reading/
│   │       └── Molgen.rs
│   └── Support/
│       └── mod.rs
└── sql/
    ├── get_case_summary.sql
    └── create_case_note.sql
```

Die Verzeichnisnamen sind Konventionen und keine zusätzliche Framework-Pflicht. Entscheidend ist die Trennung der Verantwortlichkeiten.

### Schritt 5 — Domänentypen und Invarianten definieren

Fachliche Konzepte kommen in `Domain/`, nicht in die REST-Schicht.

Beispiel:

```rust
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CaseId(pub Uuid);

#[derive(Debug, Clone)]
pub struct CaseSummary {
    pub case_id: CaseId,
    pub title: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct CaseNote {
    pub note_id: Uuid,
    pub case_id: CaseId,
    pub text: String,
}

impl CaseNote {
    pub fn new(note_id: Uuid, case_id: CaseId, text: String) -> Result<Self, String> {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Err("note text must not be empty".to_owned());
        }
        if text.len() > 4000 {
            return Err("note text must not exceed 4000 characters".to_owned());
        }
        Ok(Self { note_id, case_id, text })
    }
}
```

Die einfache Regel lautet:

> Wenn eine Regel unabhängig von HTTP, SQL und UI gilt, gehört sie in Domain/Application.

### Schritt 6 — Application Service definieren

Pro wesentlichem Use Case sollte eine Application-Funktion existieren.

Beispiel:

```rust
pub fn get_case_summary_with(
    source: &dyn CaseSummarySource,
    user_id: &str,
    case_id: Uuid,
) -> Result<CaseSummary, CaseSummaryError> {
    source.get_summary(user_id, case_id)
}
```

Für Persistenz:

```rust
pub fn create_case_note_with(
    writer: &dyn CaseNoteWriter,
    user_id: &str,
    input: CreateCaseNote,
) -> Result<CaseNote, CreateCaseNoteError> {
    let note = CaseNote::new(input.note_id, input.case_id, input.text)?;
    writer.create_note(user_id, &note)?;
    Ok(note)
}
```

Wichtig: Hier gibt es weder Rocket-Requesttypen noch `PluginEndpointRequest`, keine MSSQL-Typen und keinen ABI-Code.

Dadurch kann der Application Service ohne Dynamic Library und ohne echte Datenbank getestet werden.

### Schritt 7 — Adapter-Traits beziehungsweise Ports definieren

Die Application-Schicht hängt von einem kleinen Trait ab, der nur beschreibt, was sie benötigt.

```rust
pub trait CaseSummarySource: Send + Sync {
    fn get_summary(
        &self,
        user_id: &str,
        case_id: Uuid,
    ) -> Result<CaseSummary, String>;
}

pub trait CaseNoteWriter: Send + Sync {
    fn create_note(
        &self,
        user_id: &str,
        note: &CaseNote,
    ) -> Result<(), String>;
}
```

Das ist die entscheidende Trennstelle zwischen Fachverhalten und technischer Persistenz.

### Schritt 8 — Datenbankadapter mit `DatabaseContracts` implementieren

Der Adapter übersetzt den fachlichen Bedarf in einen neutralen Datenbank-Request.

Beispiel für einen Query:

```rust
use DatabaseContracts::{
    DatabaseRequest,
    DatabaseParameter,
    DatabaseType,
    DatabaseValue,
    QueryRequest,
    ResultColumn,
};
use PluginContracts::ApiContract::execute_database_query;

const SQL: &str = include_str!("../../sql/get_case_summary.sql");

pub struct MolgenCaseSummarySource;

impl CaseSummarySource for MolgenCaseSummarySource {
    fn get_summary(
        &self,
        _user_id: &str,
        case_id: Uuid,
    ) -> Result<CaseSummary, String> {
        let request = DatabaseRequest::Query(QueryRequest {
            statement: SQL.to_owned(),
            parameters: vec![DatabaseParameter::new(DatabaseValue::Uuid(case_id))],
            columns: vec![
                ResultColumn::new("case_id", DatabaseType::Uuid),
                ResultColumn::new("title", DatabaseType::Text),
                ResultColumn::new("status", DatabaseType::Text),
            ],
        });

        let result = execute_database_query(request, "get_case_summary")?;
        let row = result.rows.first().ok_or_else(|| "case not found".to_owned())?;

        let case_id = match row.get("case_id") {
            Some(DatabaseValue::Uuid(value)) => *value,
            _ => return Err("invalid case_id returned by database".to_owned()),
        };

        let title = match row.get("title") {
            Some(DatabaseValue::Text(value)) => value.clone(),
            _ => return Err("invalid title returned by database".to_owned()),
        };

        let status = match row.get("status") {
            Some(DatabaseValue::Text(value)) => value.clone(),
            _ => return Err("invalid status returned by database".to_owned()),
        };

        Ok(CaseSummary {
            case_id: CaseId(case_id),
            title,
            status,
        })
    }
}
```

Damit bleibt die Datenbankimplementierung hinter dem neutralen Contract. Das Domain-Plugin weiß nicht, ob der Host die Anfrage später nach Microsoft SQL Server, an ein anderes Datenbank-Plugin oder an einen Test-Dummy weiterleitet.

Für Schreiboperationen wird `DatabaseRequest::Execute` mit `execute_database_statement` beziehungsweise `execute_database_statement_result` verwendet.

### Schritt 9 — SQL als Adapter-Asset ergänzen

SQL liegt sinnvollerweise bei dem Adapter, der es besitzt:

```sql
SELECT
    case_id,
    title,
    status
FROM Cases
WHERE case_id = ?;
```

Für jede SQL-Operation sollte dokumentiert sein:

- welche Parameter in welcher Reihenfolge erwartet werden;
- welche Result-Spalten und `DatabaseType`s zurückkommen;
- ob null Zeilen zulässig sind;
- ob Read-only oder mutierend gearbeitet wird;
- welche Konsistenz-/Transaktionsannahmen bestehen.

Das SQL-Ergebnis darf nicht direkt zum HTTP-Response werden. Der Adapter mappt Datenbankzeilen zuerst in Domain-/Application-Typen.

### Schritt 10 — REST-Manifest des Plugins definieren

In `Api/mod.rs` wird jeder Endpoint im Plugin-Manifest beschrieben.

```rust
use PluginContracts::ApiContract::{
    PluginEndpointDescriptor,
    PluginQueryParameterDescriptor,
    PluginKind,
    PluginManifest,
};

const TITLE: &str = "Case notes";

pub(crate) fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "CaseNotes",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain,
    );

    manifest.endpoints = vec![
        PluginEndpointDescriptor::get("get-case-summary", "/getCaseSummary")
            .query_parameter(
                PluginQueryParameterDescriptor::required("caseId")
                    .documented("Case UUID")
                    .example("11111111-1111-1111-1111-111111111111"),
            )
            .documented(
                TITLE,
                "Returns the summary of a case",
                Some("Reads the current case summary"),
            ),
        PluginEndpointDescriptor::post("create-case-note", "/createCaseNote")
            .json_body(2 * 1024 * 1024)
            .documented(
                TITLE,
                "Creates a note for a case",
                Some("Creates and persists a case note"),
            )
            .request_body_description("CreateCaseNote payload")
            .request_body_example(serde_json::json!({
                "case_id": "11111111-1111-1111-1111-111111111111",
                "text": "Follow-up appointment requested."
            })),
    ];

    manifest
}
```

Der konkrete Convenience-Helper muss immer einen gültigen `PluginEndpointDescriptor` erzeugen. Für individuelle Query-/Body-Beschreibungen werden `PluginEndpointDescriptor::get()` beziehungsweise `post()` direkt aufgebaut und anschließend Query-Parameter, Body-Metadaten, Beispiele und Dokumentation ergänzt.

Das Manifest ist keine reine Doku. Es ist die Quelle, aus der die Dynamic API und die OpenAPI-Integration wissen, was das Plugin anbietet.

### Schritt 11 — Endpoint-Handler implementieren

Der Handler soll nur vier Dinge tun:

```text
Request parsen -> Transportdaten validieren -> Application-Funktion aufrufen -> HTTP-Response abbilden
```

Beispiel:

```rust
pub(crate) fn handle(
    request: PluginEndpointRequest,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-case-summary" => get_case_summary(&request),
        "create-case-note" => create_case_note(&request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}
```

GET-Beispiel:

```rust
fn get_case_summary(
    request: &PluginEndpointRequest,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let raw = request.raw_query.as_deref().unwrap_or("");
    let case_id = /* caseId aus Query lesen und UUID validieren */;

    let source = MolgenCaseSummarySource;
    let summary = get_case_summary_with(
        &source,
        &request.principal.user_id,
        case_id,
    )
    .map_err(|error| {
        PluginEndpointError::not_found(
            "case_not_found",
            "The case could not be found",
            error.to_string(),
        )
    })?;

    PluginEndpointResponse::json(200, &summary)
}
```

POST-Beispiel:

```rust
#[derive(Debug, Deserialize)]
struct CreateCaseNoteRequest {
    case_id: Uuid,
    text: String,
}

fn create_case_note(
    request: &PluginEndpointRequest,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    let input: CreateCaseNoteRequest = serde_json::from_slice(&request.body)
        .map_err(|error| {
            PluginEndpointError::bad_request(
                "invalid_case_note_request",
                "The case note request is invalid",
                error.to_string(),
            )
        })?;

    let writer = MolgenCaseNoteWriter;
    let note = create_case_note_with(
        &writer,
        &request.principal.user_id,
        input.into(),
    )
    .map_err(|error| {
        PluginEndpointError::internal(
            "case_note_persistence_failed",
            "The case note could not be created",
            error.to_string(),
        )
    })?;

    PluginEndpointResponse::json(201, &note)
}
```

Request Parsing, UUID-Validierung und HTTP-Fehler-Mapping gehören hierher; die Fachregeln gehören in Domain/Application.

### Schritt 12 — Datenbankfähigkeit ins Plugin verdrahten

Das Plugin erhält Host-Capabilities in `on_load_with_host`.

Das vorhandene Muster:

```rust
#[derive(Default, Clone)]
pub(crate) struct CaseNotes {
    loaded: bool,
    database_executor: Option<PluginDatabaseCapability>,
}
```

Dann:

```rust
fn on_load_with_host(&mut self, host: &PluginHostServices) -> bool {
    self.database_executor = host.database;
    self.on_load()
}
```

Und beim Endpoint-Dispatch:

```rust
PluginContracts::ApiContract::with_database_executor(
    self.database_executor,
    || Api::handle(request),
)
```

Im Adapter werden `execute_database_query(...)` oder `execute_database_statement(...)` verwendet. Der aktuelle Cancellation-Kontext wird dabei automatisch über die Database Capability weitergereicht.

Ein Domain-Plugin soll keine globale direkte Datenbankverbindung aufbauen, wenn die neutrale Plugin-Database-Capability verfügbar ist.

### Schritt 13 — Plugin-Entry-Point und ABI V2 exportieren

`src/lib.rs` implementiert `IPlugin` und verwendet den bestehenden Export-Macro.

```rust
use PluginContracts::{
    declare_plugin,
    IPlugin::IPlugin,
    ApiContract::{
        PluginCancellation,
        PluginEndpointError,
        PluginEndpointRequest,
        PluginEndpointResponse,
        PluginHostServices,
        PluginManifest,
        PluginDatabaseCapability,
    },
};

impl IPlugin for CaseNotes {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "CaseNotes".to_owned()
    }

    fn on_load(&mut self) -> bool {
        self.loaded = true;
        true
    }

    fn on_load_with_host(&mut self, host: &PluginHostServices) -> bool {
        self.database_executor = host.database;
        self.on_load()
    }

    fn on_unload(&mut self, _cancellation: &PluginCancellation) -> bool {
        self.loaded = false;
        self.database_executor = None;
        true
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }

    fn manifest(&self) -> PluginManifest {
        Api::manifest()
    }

    fn handle_endpoint(
        &self,
        request: PluginEndpointRequest,
        cancellation: &PluginCancellation,
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        if cancellation.is_cancelled() {
            return Err(PluginEndpointError::new(
                499,
                "plugin_cancelled",
                "plugin call cancelled",
                None,
            ));
        }

        PluginContracts::ApiContract::with_database_executor(
            self.database_executor,
            || Api::handle(request),
        )
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(CaseNotes::default())
}

declare_plugin!(CreatePlugin);
```

`declare_plugin!(CreatePlugin)` ist wichtig: Das SDK exportiert darüber das stabile **ABI-V2-Konstruktorsymbol `InstantiateV2`**. Kein eigenes, ad-hoc FFI-Interface bauen.

### Schritt 14 — Principal und Session als Security Boundary behandeln

Das Plugin erhält einen bereinigten `PluginPrincipal` mit:

```text
user_id
username
given_name
family_name
groups
session_id
```

Das Plugin soll nicht erwarten, dass Browser-Cookie, JWT, Refresh Token oder Keycloak Client Secret verfügbar sind.

Verwendet werden:

```rust
request.principal.user_id
request.principal.groups
request.principal.session_id
```

Wenn ein Plugin Session-State besitzt, muss `on_session_closed()` implementiert und nur der eigene Zustand bereinigt werden. Als Cache-Key ist die opaque Session-ID zu verwenden; niemals das rohe Session-Cookie.

### Schritt 15 — Lang laufende Arbeit cancellation-aware machen

Jeder Endpoint erhält `PluginCancellation`.

Vor teurer Arbeit und an sinnvollen Schleifen-/Batch-Grenzen prüfen:

```rust
if cancellation.is_cancelled() {
    return Err(PluginEndpointError::new(
        499,
        "plugin_cancelled",
        "plugin call cancelled",
        None,
    ));
}
```

Für Datenbankzugriffe sind `PluginContracts::ApiContract::execute_database(...)` beziehungsweise die typisierten Helper zu verwenden, damit der aktive Cancellation-Kontext über die Database Capability weitergegeben wird.

Keine detached Arbeit starten, die über den Plugin-Call hinausläuft, wenn deren Lebensdauer nicht ausdrücklich vom Plugin-Lifecycle beherrscht und beim Quiescing berücksichtigt wird.

### Schritt 16 — Deployment und Discovery einbinden

Der Runtime-Host sucht Plugins relativ zu seinem Plugin-Root. Im normalen Source-Build-Staging liegen Domain-Plugins direkt unter:

```text
deployment/<debug-or-release>/plugins/
```

Datenbank-Plugins liegen darunter:

```text
deployment/<debug-or-release>/plugins/database/<PluginName>/
```

Für `CaseNotes` sieht das Staging typischerweise so aus:

```text
deployment/release/plugins/libCaseNotes.<ext>
```

Wenn das Plugin Teil der normalen Produktdistribution wird, ist das Build-/Staging-Skript anzupassen. Nicht dauerhaft auf eine DLL/SO/DYLIB in einem Entwicklerverzeichnis vertrauen.

### Schritt 17 — Required oder Optional entscheiden

Der Host unterstützt Required-/Optional-Loading.

Required sollte nur verwendet werden, wenn das Backend ohne das Plugin seine vorgesehene API nicht bereitstellen kann.

Aktuell benötigt der API-Startup bestimmte REST-Endpoint-Verträge, die von den eingebauten Anwendungsabläufen verwendet werden. Das bereitstellende Plugin wird aus dem Manifest-Katalog aufgelöst; die Anwendungsschicht ist damit nicht an einen konkreten Plugin-Namen gekoppelt. Eine neue, unabhängige Fachfunktion kann bei einer schrittweisen Einführung optional sein.

Wichtig:

> Dass ein Plugin technisch geladen werden kann, bedeutet noch nicht, dass die API ready ist.

Ein required Plugin muss geladen, erfolgreich registriert und `Ready` sein, bevor `/readyz` erfolgreich sein kann.

### Schritt 18 — Tests in Schichten schreiben

Der Dynamic-Library-Test darf nicht der einzige Test sein.

#### 18.1 Domain-Tests

Fachinvarianten ohne Host und Datenbank testen:

```rust
#[test]
fn note_text_must_not_be_empty() {
    let result = CaseNote::new(
        Uuid::new_v4(),
        CaseId(Uuid::new_v4()),
        "   ".to_owned(),
    );

    assert!(result.is_err());
}
```

#### 18.2 Application-Tests

Fake-Adapter verwenden:

```rust
struct FakeSource;

impl CaseSummarySource for FakeSource {
    fn get_summary(
        &self,
        user_id: &str,
        case_id: Uuid,
    ) -> Result<CaseSummary, String> {
        assert_eq!(user_id, "user-1");
        Ok(CaseSummary {
            case_id: CaseId(case_id),
            title: "Example".to_owned(),
            status: "open".to_owned(),
        })
    }
}
```

Damit wird nachgewiesen, dass die Application-Funktion keine versehentliche Infrastructure-Kopplung enthält.

#### 18.3 API-/Manifest-Tests

Prüfen:

- Endpoint-IDs sind eindeutig;
- Pfade stimmen;
- HTTP-Methoden stimmen;
- Pflicht-Query-Parameter sind deklariert;
- Body-Limits sind deklariert;
- OpenAPI-Metadaten sind vorhanden, soweit erforderlich;
- ungültige Payloads werden in den vorgesehenen HTTP-Fehler übersetzt.

#### 18.4 Host-Integrationstests

Ein echtes `cdylib`-Fixture verwenden und prüfen:

- Library wird über die echte ABI-Grenze geladen;
- `InstantiateV2` funktioniert;
- Manifest überschreitet die Grenze korrekt;
- Endpoint-Aufruf funktioniert;
- parallele Calls bleiben begrenzt;
- Timeout/Cancellation wird weitergereicht;
- Unload wartet auf laufende Arbeit;
- `on_unload` und `destroy` behalten sichere Retry-Semantik.

Die vorhandenen `PluginHost/tests/`-Fixtures dienen dafür als Vorlage.

**Parallelität hängt vom Executor ab:** `InProcessExecutor` kann bis zu `min(worker_threads, max_concurrent_calls)` Plugin-Operationen gleichzeitig ausführen. `ProcessExecutor` hat aktuell einen einzelnen Worker-Prozess mit einer Single-Flight-IPC-Gate; dort beträgt die effektive parallele Plugin-Ausführung daher `1`. `max_concurrent_calls` begrenzt in beiden Fällen die zugelassenen Calls, ist im Prozessmodus aber keine Parallelitätsangabe. Die Health-Diagnostik weist `max_parallel_plugin_calls` separat aus.

#### 18.5 Datenbank-Integrationstests

Eine disposable Nicht-Produktionsdatenbank mit bekanntem Schema verwenden. Adapter und echtes SQL separat vom allgemeinen Plugin-Lifecycle testen.

### Schritt 19 — Den kompletten Request-Pfad manuell nachvollziehen

Nach der Implementierung einmal einen Request von außen nach innen verfolgen:

```text
GET /getCaseSummary?caseId=...
        |
        v
Rocket-Route aus Plugin-Manifest
        |
        v
UserApi authentifiziert + autorisiert
        |
        v
PluginEndpointRequest
        |
        v
PluginHost::handle_endpoint
        |
        v
ABI V2 -> CaseNotes::handle_endpoint
        |
        v
Api::get_case_summary
        |
        v
Application::get_case_summary_with
        |
        v
Adapters::MolgenCaseSummarySource
        |
        v
DatabaseContracts::DatabaseRequest::Query
        |
        v
Host Database Capability
        |
        v
MolgenDB
        |
        v
Microsoft SQL Server
        |
        v
DatabaseContracts::ResultSet
        |
        v
Domain/Application Mapping
        |
        v
PluginEndpointResponse JSON
        |
        v
HTTP Response
```

Wenn dieser Weg nicht klar darstellbar ist, vermischt das Plugin wahrscheinlich Verantwortlichkeiten.

### Schritt 20 — Dokumentation vor dem Abschluss hinzufügen

Jedes produktive Plugin sollte mitliefern:

```text
Plugins/<PluginName>/README.md
Plugins/<PluginName>/README_DE.md
```

Mindestens dokumentieren:

- Zweck und fachliche Verantwortung;
- Plugin-Typ und Paketversion;
- REST-Endpunkte sowie Request-/Response-Beispiele;
- Application-Funktionen/Use Cases;
- Fachinvarianten;
- Datenbankabhängigkeiten;
- Cache-/Session-Verhalten;
- Build-/Umgebungsanforderungen;
- Testkommandos;
- operative Limits;
- Kompatibilitätserwartungen.

### Komplette Minimal-Checkliste

Diese Liste kann als Pull-Request-Checkliste für jedes neue Domain-Plugin verwendet werden:

```text
[ ] Fachfunktion ist als Use Case beschrieben
[ ] REST-Methoden, Pfade, Payloads, Responses und Fehler sind definiert
[ ] Plugin-Crate ist Workspace-Member
[ ] crate-type enthält cdylib
[ ] Domain-Typen/-Regeln sind von Transportcode getrennt
[ ] Application Services sind ohne Rocket- und SQL-Typen aufrufbar
[ ] Adapter-Traits sind an der Application-Grenze definiert
[ ] Datenbankzugriff verwendet DatabaseContracts
[ ] SQL liegt isoliert bei den technischen Adaptern
[ ] Keine direkte MSSQL-Connection-Factory im Domain-Plugin
[ ] Manifest beschreibt alle Endpoints und OpenAPI-Metadaten
[ ] Api::handle mappt Endpoint-IDs auf Handler
[ ] IPlugin ist implementiert
[ ] declare_plugin!(CreatePlugin) ist vorhanden
[ ] on_load_with_host erhält benötigte Host-Capabilities
[ ] Cancellation wird für lange Operationen berücksichtigt
[ ] Session-State implementiert bei Bedarf on_session_closed
[ ] Deployment-/Staging-Pfad ist definiert
[ ] Required-/Optional-Policy ist bewusst gewählt
[ ] Domain-Unit-Tests existieren
[ ] Application-/Adapter-Tests existieren
[ ] Manifest-/API-Tests existieren
[ ] Echte ABI-Integrationstests existieren
[ ] DB-Integrationstests existieren, soweit erforderlich
[ ] Englische und deutsche README existieren
```

### Häufige Fehler vermeiden

**Fehler: Business-Logik in `Api/mod.rs`.** Dort nur Request Parsing und Mapping halten; für den Use Case eine Application-Funktion aufrufen.

**Fehler: SQL direkt im Endpoint-Handler.** Der Handler ruft den Application Service auf; der Application Service verwendet einen Adapter.

**Fehler: Das Domain-Plugin öffnet selbst eine MSSQL-Verbindung.** `DatabaseContracts` und die Host Database Capability verwenden, damit Datenbanktechnik im DataSource-Plugin bleibt.

**Fehler: Rocket-Routen direkt im Plugin registrieren.** Das Manifest beschreibt Routen; `UserApi` mountet sie dynamisch.

**Fehler: Authentisierungsmaterial über die Plugin-Grenze geben.** Das Plugin erhält einen bereinigten Principal, keine Cookies oder Tokens.

**Fehler: Cancellation ignorieren.** Ein Host-Timeout kann beliebigen Rust-Code nicht sicher gewaltsam beenden. Plugin-Operationen müssen kooperieren.

**Fehler: Legacy-Funktionen löschen, sobald der neue Endpoint funktioniert.** In der aktuellen Migration bleiben Compatibility-Pfade gegebenenfalls bestehen, bis die letzten Konsumenten migriert sind.

**Fehler: Das Plugin standardmäßig global stateful machen.** Zunächst request-lokalen bzw. fachlichen Zustand bevorzugen. Wenn Session-State nötig ist, Ownership, Limits und Cleanup explizit machen.

### Die goldene Regel

Im Zweifel diese Kette erhalten:

```text
REST Contract
   -> Endpoint Adapter
   -> Application Use Case
   -> Domain Rules
   -> Technical Adapter
   -> DatabaseContracts / External Port
   -> Infrastructure Plugin
```

Genau diese Reihenfolge macht ein Domain-Plugin unabhängig testbar, dynamisch ladbar, an der Infrastrukturgrenze austauschbar und sicher weiterentwickelbar, ohne zu einer zweiten Kopie von `UserApi` oder der Datenbankimplementierung zu werden.
