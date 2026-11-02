# EZF-Backend

[English documentation](README.md) · [REST-API-Architektur](docs/REST_API_ARCHITECTURE_DE.md) · [Datenbank-Plugin-Architektur](docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md) · [PatientMaster-Ownership](docs/PATIENT_MASTER_OWNERSHIP_DE.md)

`EZF-Backend` ist ein modularer Rust-Backenddienst für Patienten-, Prozess-, Formular-, View-, Dataset- und genetische Variantendaten. Der Dienst kombiniert eine Rocket-REST-API mit OIDC-Authentifizierung über Keycloak, serverseitigen Sessions, Keycloak-UMA-Autorisierung, einem domänenneutralen Datenbank-Plugin-Vertrag und dynamisch geladenen Domain-/Datenquellen-Plugins.

Dieses README ist eine Dokumentationsaufnahme des mitgelieferten Projektarchivs, geprüft gegen Quellbaum und Manifeste am **02.10.2026**.

> [!CAUTION]
> **Das mitgelieferte Archiv darf nicht unverändert produktiv eingesetzt werden.** Es enthält umgebungsspezifische Konfiguration und Credential-Material, unter anderem Rocket-Secret-Material, Datenbank-Zugangsdaten und einen GHCR-Login-Helper. Alle im Archiv oder dessen Historie enthaltenen Credentials sind als offengelegt zu behandeln: rotieren, aus Repository und Image-Kontext entfernen und Laufzeit-Secrets ausschließlich über geschützte Secret-Mechanismen injizieren.

## Inhalt

- [Projektstand](#projektstand)
- [Architektur](#architektur)
- [Plugin-Architektur](#plugin-architektur)
- [Datenbankgrenze und Migrationsstand](#datenbankgrenze-und-migrationsstand)
- [REST-API](#rest-api)
- [Authentifizierung und Autorisierung](#authentifizierung-und-autorisierung)
- [Sessions und Plugin-Session-Cleanup](#sessions-und-plugin-session-cleanup)
- [Konfiguration](#konfiguration)
- [Build und Deployment](#build-und-deployment)
- [Administrative CLI](#administrative-cli)
- [Caches und Laufzeitgrenzen](#caches-und-laufzeitgrenzen)
- [Tests](#tests)
- [Betriebsrelevante Hinweise und bekannte Einschränkungen](#betriebsrelevante-hinweise-und-bekannte-einschränkungen)
- [Projektstruktur](#projektstruktur)
- [Weiterführende Dokumentation](#weiterführende-dokumentation)
- [Lizenz](#lizenz)

## Projektstand

| Bereich                                      | Aktueller Stand                                                                             |
| -------------------------------------------- | ------------------------------------------------------------------------------------------- |
| Workspace-Version                            | `3.5.0`                                                                                     |
| Rust Edition                                 | `2024`                                                                                      |
| HTTP-Framework                               | Rocket `0.5.1`                                                                              |
| Ausführbares Crate                           | `BackendSrv`                                                                                |
| Listener                                     | laut mitgelieferter `Rocket.toml`: `0.0.0.0:8081`                                           |
| API-Präfix                                   | `/` in den mitgelieferten Templates                                                         |
| Für Release-Skript verwendetes Login-Feature | `login_required`                                                                            |
| Swagger-Unterstützung                        | in `UserApi` enthalten; wird aktiviert, wenn `BackendSrv` mit Swagger-Option gestartet wird |
| Stabile Plugin-ABI                           | V2, Konstruktorsymbol `InstantiateV2`                                                       |
| Logischer Plugin-Vertrag                     | Version `7`                                                                                 |
| API-erforderliche Endpoint-Verträge          | aus Plugin-Manifests zur Laufzeit aufgelöste REST-Endpunkte                                 |
| Aktuell implementiertes Datenbank-Plugin     | `MolgenDB` (`DataSource`)                                                                   |
| Standard-Plugin-Call-Timeout                 | `30 s`                                                                                      |
| Standard-Unload-Timeout                      | `10 s`                                                                                      |
| Standard-Timeout für Lifecycle-Callbacks     | `10 s`                                                                                      |
| Standardgrenze zugelassener Calls je Plugin  | `32`                                                                                        |
| Session-Cookie                               | `sid_token`                                                                                 |

Die Plugin-Paketversionen werden separat gepflegt und sind aktuell:

| Plugin           | Paketversion | Typ           |
| ---------------- | -----------: | ------------- |
| `ProcessTracker` |      `2.0.0` | Domain        |
| `VariantFilter`  |      `0.9.8` | Domain-Plugin |
| `MolgenDB`       |      `2.1.0` | Datenquelle   |

Im aktuellen Workspace existieren **kein `Onkostar`- und kein `Panels`-Crate**. Ältere READMEs, die diese Plugins nennen, beziehen sich auf einen früheren Projektstand.

### Versionierung über Build-Skripte

Workspace- und Nicht-Plugin-Pakete verwenden die Workspace-Version. `set_enviro.sh` ändert Plugin-Paketversionen absichtlich nicht, damit diese weiterhin durch die Plugin-Autoren gepflegt werden.

Die Shell-Buildskripte verändern Cargo-Manifeste außerdem direkt und können `.bak`-Dateien erzeugen. Nach jedem Lauf sollte der Diff kontrolliert werden.

## Architektur

Die Architektur trennt HTTP-/Security-Plattform, dynamische Fachlogik und konkrete Datenbanktechnik.

```mermaid
flowchart LR
    Client[Browser / API-Client] --> API[UserApi / Rocket]
    Operator[Operator / CLI] --> Backend[BackendSrv]

    subgraph Service[Backend-Prozess]
        API --> Auth[OIDC + Sessions + UMA]
        API --> Static[Statische API]
        API --> Dynamic[Dynamische Plugin-Routen]
        Backend --> Host[PluginHost]
        Host --> Catalog[PluginCatalog]
        Auth --> UI[UseCases / UserIdentity]
        UI --> Infra[Infrastructure]
        Dynamic --> Host
    end

    subgraph Plugins[Dynamische Plugins]
        Host --> PM[PatientMaster]
        Host --> PT[ProcessTracker]
        Host --> VF[VariantFilter]
        Host --> MDB[MolgenDB]
    end

    Infra -->|DatabaseContracts / registrierter DB-Callback| MDB
    PM -->|HostServices-DB-Capability| Host
    PT -->|DatabaseContracts + Kompatibilität| MDB
    VF -->|DatabaseContracts| MDB
    MDB --> SQL[(Microsoft SQL Server)]
    Auth <--> KC[Keycloak]
    KC <--> IDP[Optionaler Upstream-IdP / LDAP-ADFS-Boundary]
```

### Verantwortungsgrenzen

| Komponente          | Verantwortung                                                                                                                        |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `BackendSrv`        | Startup, Konfigurations-Bootstrap, CLI-Dispatch, Plugin-Preload, Import/Export und Verbindungstest                                   |
| `UserApi`           | Rocket-Routen, Auth-/Authorization-Guards, Sessions, CORS, statische API, Dynamic-API-Bridge, OpenAPI/Swagger                        |
| `UseCases`          | Benutzeridentitäts-Persistenzvertrag und Dataset-Transfer-Service; kein Patienten-Stammdatenservice                                  |
| `Infrastructure`    | Composition Root, UserIdentity-/DataTransfer-Adapter und gemeinsame DB-Capability-Verdrahtung                                        |
| `PluginContracts`   | Rust-seitiges Plugin-SDK, Manifest, Endpoint-Modell, Catalog, Database-Capability und Session-Kontext                                |
| `PluginAbi`         | stabile C-kompatible ABI V2, Buffer-Ownership, Cancellation und Host-Services                                                        |
| `PluginHost`        | Dynamic-Library-Loading, Manifestvalidierung, Catalog, begrenzte Ausführung, Health/Readiness, Quiescing, Unload und Destroy         |
| `DatabaseContracts` | neutrale Datenbank-Requests/Ergebnisse/Fehler ohne applikationsspezifische DTOs                                                      |
| `MolgenDB`          | technisches Microsoft-SQL-Server-Plugin für neutrale Datenbankanfragen                                                               |
| `PatientMaster`     | Patientenlisten-/Zähl-/Persistenz-Use-Cases, Query-/Filtersemantik, Patientenmodelle, SQL-Mapping und Patienten-REST-Manifest        |
| `ProcessTracker`    | Prozess/Form/View/Dataset-Services plus endpoint-basierter REST-Dispatch                                                             |
| `VariantFilter`     | sessionbezogenes SNV-Loading, Cache-Lesen und Filtern                                                                                |
| `ApplicationConfig` | Konfigurationstypen und Runtime-Pfad-Helper; `MainConfig` wird beim Startup geladen und explizit übergeben, nicht global gespeichert |

## Plugin-Architektur

### ABI-V2-Grenze

Die Dynamic-Library-Grenze ist bewusst C-kompatibel. Rust-Trait-Objekte und Rust-eigene Container überschreiten die Bibliotheksgrenze nicht.

ABI V2 stellt bereit:

- Konstruktorsymbol `InstantiateV2`
- versionierte `PluginHostServicesV2` und `PluginVTableV2`
- explizite `AbiSlice` und allocator-neutrale `AbiBuffer`
- explizites pluginseitiges `free_buffer`
- Begrenzung der ABI-Puffer auf `64 MiB`
- kooperative Cancellation für Endpoint-, Datenbank-, Session-, Unload- und Destroy-Operationen
- Panic-Abschirmung auf Host-Seite

Der logische Plugin-Manifestvertrag ist Version `8`. Er enthält Pluginname/-version/-typ, Endpoint-Deskriptoren inklusive HTTP-Methode, Pfad, Query-Parametern, Body-Limits, Content-Type und OpenAPI-Metadaten.

### Ladepolitik

Beim API-Startup werden Plugins ohne Benennung konkreter Implementierungen entdeckt. Die Kern-API definiert ihre erforderlichen REST-Endpoint-Verträge; deren Implementierung wird über den geladenen Plugin-Katalog aufgelöst. Weitere entdeckte Plugins sind standardmäßig optional, sofern keine strengere Policy gesetzt wird.

Der Ladevorgang erzeugt einen strukturierten Report mit:

- angefordertem Plugin-Root
- kanonisierten gefundenen Bibliotheken
- erfolgreich geladenen Plugins
- bereits geladenen Pfaden
- Ladefehlern mit Required-/Optional-Einstufung

Die Catalog-Registrierung validiert Manifest-Konflikte, bevor das Plugin im Laufzeit-Catalog sichtbar wird. Schlägt die Registrierung fehl, werden geladene Instanz und Bibliothek zurückgerollt.

### Concurrency und Lifecycle

Jedes geladene Plugin besitzt eine eigene, begrenzte Runtime-Gate.

Im **InProcessExecutor** können Plugin-Operationen parallel ausgeführt werden, höchstens bis `min(worker_threads, max_concurrent_calls)`. `max_concurrent_calls` ist dabei die Admission-Grenze für laufende und wartende Aufrufe, nicht die Zahl der Ausführungs-Threads.

Der **ProcessExecutor** arbeitet dagegen aktuell mit genau einem Worker-Prozess und einer Single-Flight-IPC-Gate. Deshalb läuft in diesem Modus höchstens **eine Plugin-Operation gleichzeitig im Kindprozess** – unabhängig von `worker_threads` oder `max_concurrent_calls`. Weitere zugelassene Calls können in der Runtime-Queue oder auf der IPC-Gate warten und dabei Host-Runtime-Ressourcen belegen. Der Health-Snapshot weist deshalb `max_parallel_plugin_calls` getrennt aus: im In-Process-Modus `min(worker_threads, max_concurrent_calls)`, im aktuellen Prozessmodus `1`. Echte parallele Prozessausführung erfordert mehrere Worker-Instanzen oder ein multiplexiertes Ausführungsprotokoll.

Unload ist ein Quiescing-Protokoll:

1. Plugin auf `Stopping` setzen;
2. zugelassene Calls kooperativ abbrechen;
3. bis zum Unload-Timeout auf das Leeren der aktiven Calls warten;
4. `on_unload` auf dem Lifecycle-Worker ausführen;
5. `destroy` erst nach erfolgreichem `on_unload` ausführen;
6. Plugin und Bibliothek erst nach erfolgreichem Destroy aus dem Registry-Bestand entfernen.

Der Host **beendet niemals einen Plugin-Thread gewaltsam und invalidiert keinen Plugin-Speicher, solange noch Code aus der Bibliothek ausgeführt werden kann**. Ein Lifecycle-Timeout lässt das Runtime-Objekt in `Stopping` registriert, bis der Callback tatsächlich zurückkehrt; danach kann ein Unload sicher erneut versucht werden.

### Health und Readiness

Der Plugin-Health-Status kennt `Loading`, `Ready`, `Degraded`, `Stopping`, `Failed` und `Unloaded` sowie aktive Calls und Fehlerzähler.

`plugin_host.check_readiness()` schlägt fehl, sobald ein geladenes Plugin nicht `Ready` ist; das Backend ruft die Methode auf seiner explizit verwalteten Host-Instanz auf.

Der HTTP-Endpunkt `/readyz` prüft zusätzlich, ob die API-required Plugins vorhanden und gesund sind, und führt einen read-only Datenbank-Connectivity-Test aus. `/healthz` ist ein leichter, unauthentifizierter Liveness-Endpunkt und liefert `ok`.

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

| Use Case           | Eingabe              | Ausgabe       | Seiteneffekt            |
| ------------------ | -------------------- | ------------- | ----------------------- |
| `get_case_summary` | `case_id`            | `CaseSummary` | keiner                  |
| `create_case_note` | `case_id`, Notiztext | `CaseNote`    | Datenbankschreibzugriff |

Beantworte an dieser Stelle vier Fragen:

1. Was ist die eigentliche Fachoperation?
2. Welche Eingaben sind Pflicht, welche optional?
3. Welche Invarianten müssen immer gelten?
4. Welche externen Abhängigkeiten werden benötigt?

Aus diesen Antworten entstehen Domain- und Application-Schicht. Die REST API ist nur ein Delivery-Mechanismus für diese Use Cases.

### Schritt 2 — REST-API-Vertrag definieren

Definiere die API, bevor die Implementierung geschrieben wird.

Für das Beispiel:

| Methode | Pfad              | Endpoint-ID        | Request        | Response           |
| ------- | ----------------- | ------------------ | -------------- | ------------------ |
| GET     | `/getCaseSummary` | `get-case-summary` | Query `caseId` | JSON `CaseSummary` |
| POST    | `/createCaseNote` | `create-case-note` | JSON Body      | JSON `CaseNote`    |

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

| HTTP-Status | Bedeutung                                                  |
| ----------: | ---------------------------------------------------------- |
|       `400` | fehlerhafte oder ungültige Eingabe                         |
|       `401` | nicht authentifiziert; normalerweise Aufgabe von `UserApi` |
|       `403` | nicht autorisiert; normalerweise `UserApi`/UMA             |
|       `404` | Fachobjekt nicht vorhanden                                 |
|       `409` | fachlicher Konflikt, falls relevant                        |
|       `500` | unerwarteter Plugin-/Serverfehler                          |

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

Aktuell benötigt der API-Startup die REST-Endpoint-Verträge, die von den eingebauten Anwendungsabläufen verwendet werden. Das bereitstellende Plugin wird aus dem Manifest-Katalog aufgelöst; die Anwendungsschicht kennt damit keinen konkreten Plugin-Namen. Eine neue, unabhängige Fachfunktion kann bei einer schrittweisen Einführung optional sein.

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

## Datenbankgrenze und Migrationsstand

Die Zielarchitektur hält Fach-/Applikationslogik außerhalb des Datenbank-Plugins:

```text
UseCases / Plugin Application Service
        |
        v
Application Port / Adapter
        |
        v
DatabaseContracts
        |
        v
PluginHost
        |
        v
MolgenDB
        |
        v
Microsoft SQL Server
```

`DatabaseContracts` definiert neutrale `DatabaseRequest`-Varianten (`Query` und `Execute`), typisierte Parameter, deklarierte Result-Spalten, Result-Sets, Ausführungsergebnisse und kategorisierte Datenbankfehler.

### Fachliche Ownership von PatientMaster

`PatientMaster` ist fachlicher Eigentümer von `GET /getPatientList`, `GET /getTableRowCount` und `POST /persistPatient`. Das Plugin besitzt Endpunktvalidierung, Filtersemantik, Patientenmodelle, Use-Case-Orchestrierung, SQL-Assets und das Mapping zwischen Patienten-Typen und neutralen `DatabaseContracts`-Ergebnissen. `UserApi` veröffentlicht Plugin-Manifeste lediglich als HTTP-Routen und wendet Session-/Authentifizierungs-/Autorisierungsrichtlinien an. `MolgenDB` stellt die technische Datenbankausführung bereit und kennt keine patientenspezifische Semantik.

Benutzerpersistenz ist eine getrennte Verantwortung von `UserIdentity`: `UseCases::UserIdentity` definiert den Applikationsvertrag, `Infrastructure::UserIdentity` stellt den konkreten Adapter bereit. Aus gemeinsamen Datenbanktabellen lässt sich keine gemeinsame fachliche Eigentümerschaft ableiten.

### DatasetTransfer

Dataset-Import/-Export ist jetzt über `UseCases::DataTransfer::Application::DatasetTransferService` gekapselt. `BackendSrv` verwendet den Application Service direkt; Aufbau und Ausführung der Plugin-Endpoint-Requests liegen im Adapter `Infrastructure::DataTransfer`. `UserApi` ist nicht mehr Teil des CLI-Pfades.

### ProcessTracker-Migrationsstand

Die folgenden REST-Flows verwenden aktuell lokale ProcessTracker-Application-Services und neutrale Datenbankadapter:

- `/getTreeByProcessId`
- `/getProcessListById`
- `/getProcessById`
- `/getFormById`
- `/getRecursiveFormById`
- `/getFieldExtension`
- `/getViewByProcessIdRowCount`
- `/getViewByProcessId`
- `/exportDataset`

Die Adapter besitzen die jeweiligen SQL-Assets, erzeugen typisierte `DatabaseContracts`-Requests, validieren UUID-basierte IDs, soweit vorgesehen, und rufen `IPlugin::execute_database` auf.

Die Legacy Function-/Protocol-Kompatibilität wurde entfernt; Endpoint-Verträge sind der einzige REST-Dispatch-Vertrag.

Die Plugin-Runtime besitzt keine globale Factory und keine impliziten globalen Host-Zustände. Backend-Komponenten erhalten die `Arc<PluginHostInstance>` explizit; Laden, Dispatch, Readiness, Datenbank-Capabilities und Session-Lifecycle laufen über genau diese Instanz.

## REST-API

Alle HTTP-/Security-Belange liegen in `UserApi`. Dynamische Domain-Plugins liefern Endpoint-Deskriptoren; sie erzeugen selbst keine Rocket-Routen.

### Statische Endpunkte

| Methode | Pfad                | Zweck                                                                             |
| ------- | ------------------- | --------------------------------------------------------------------------------- |
| GET     | `/login`            | Start des OIDC-Login-Flows                                                        |
| GET     | `/redirect`         | OIDC-Callback                                                                     |
| GET     | `/logout`           | Logout-/Session-Weiterleitung                                                     |
| GET     | `/getlogout`        | Logout-Hilfsroute                                                                 |
| GET     | `/isAuthenticated`  | Authentifizierungsstatus                                                          |
| GET     | `/healthz`          | Liveness-Probe                                                                    |
| GET     | `/readyz`           | Readiness für Plugins + Datenbank                                                 |
| GET     | `/version`          | Backend-Version                                                                   |
| GET     | `/pluginCatalog`    | JSON-Liste der Domain-Plugin-Manifeste mit mindestens einem deklarierten Endpunkt |
| GET     | `/getLoginUrl`      | konfigurierte Login-URL                                                           |
| GET     | `/getLogoutUrl`     | konfigurierte Logout-URL                                                          |
| GET     | `/getTableRowCount` | Patientenzahl                                                                     |
| GET     | `/getPatientList`   | Patientenliste                                                                    |
| POST    | `/persistPatient`   | Patientenpersistenz                                                               |
| POST    | `/persistLogFromUi` | UI-Logging                                                                        |

Die mitgelieferten Templates verwenden `/` als `baseUrlExtension`. Ein anderes Präfix wird normalisiert und auf API-Mount und Swagger/OpenAPI-Servermetadaten angewendet.

### ProcessTracker-Endpunkte

| Methode | Pfad                           | Zweck                                                                                        |
| ------- | ------------------------------ | -------------------------------------------------------------------------------------------- |
| GET     | `/getTreeByProcessId`          | aktive Prozessinstanzen und ihre rekursiven Formularbäume anhand der Prozessdefinitions-UUID |
| GET     | `/getProcessListById`          | Prozessvorlagen oder Patientenprozesse                                                       |
| GET     | `/getProcessById`              | einzelne Prozessvorlage oder Prozessinstanz                                                  |
| GET     | `/getFormById`                 | einzelnes Template oder Prozessformular                                                      |
| GET     | `/getRecursiveFormById`        | rekursive Child-Form-Daten                                                                   |
| GET     | `/getFieldExtension`           | dynamische Field-Extension-Werte                                                             |
| GET     | `/getViewByProcessIdRowCount`  | Row-Count einer Process-View                                                                 |
| GET     | `/getViewByProcessId`          | prozessbezogene Patientensicht                                                               |
| POST    | `/persistProcessTemplate`      | Prozess-Template speichern                                                                   |
| POST    | `/persistProcessForm`          | Prozessformular speichern                                                                    |
| POST    | `/persistRecursiveProcessForm` | rekursives Prozessformular speichern                                                         |
| POST    | `/exportDataset`               | Prozessdaten exportieren                                                                     |
| POST    | `/importDataset`               | Prozessdaten importieren                                                                     |

### VariantFilter-Endpunkte

| Methode | Pfad             | Zweck                                                                                 |
| ------- | ---------------- | ------------------------------------------------------------------------------------- |
| POST    | `/loadSnvData`   | SNV-Daten für eine oder mehrere eindeutige Patienten-UUIDs in den Session-Cache laden |
| GET     | `/getSnvCache`   | SNV-Daten des aktuellen Sessionscopes liefern                                         |
| POST    | `/filterSnvData` | aktuellen SNV-Cache mit typisiertem `FilterSettings` filtern                          |

### Härtung der Dynamic API

Für jede dynamische Route führt `UserApi` aus:

1. Authentifizierung und Autorisierung;
2. Prüfung des deklarierten Content-Types;
3. Durchsetzung des Endpoint-Body-Limits;
4. Erzeugung eines bereinigten `PluginPrincipal`;
5. Weitergabe an `PluginHost`;
6. Validierung von Status, Content-Type und Headern vor der HTTP-Antwort.

OpenAPI wird aus statischen Endpunkten und dem geladenen Plugin-Catalog erzeugt. Endpoint-Kollisionen eines Plugins werden vor dem Mounting der kombinierten API abgewiesen.

## Authentifizierung und Autorisierung

### OIDC / Keycloak

Das Backend implementiert den OIDC Authorization-Code-Flow über Keycloak. `preferredidp` kann als Keycloak-Parameter `kc_idp_hint` verwendet werden.

Die Identitätsquelle wird über `oiidentitysource` gewählt:

- `keycloak` / `kc`: direkte Keycloak-Identität
- `auto` / `hybrid` / `mixed`: zuerst Keycloak-vermittelte LDAP-/ADFS-Boundary, danach Fallback auf direkte Keycloak-Identität
- andere Werte wählen im aktuellen Code den LDAP-Boundary-Zweig; aufgrund dieser permissiven Interpretation sollten ausschließlich die dokumentierten Werte eingesetzt werden

Die JWT-Prüfung verwendet OIDC-Discovery und JWKS-basierte Signaturprüfung. Audience-/Issuer-Prüfungen werden entsprechend der aktiven Identitätsquelle durchgeführt.

### Sessions

Der Browser erhält ein opakes `sid_token`-Cookie. Der serverseitige Sessionzustand hält die benötigten Tokeninformationen und die Ablaufzeit.

Die Plugin-Grenze erhält ausschließlich einen bereinigten Principal:

- User-ID
- Username
- Vor-/Nachname
- Gruppen
- opaquer `session_id`

Das rohe Session-Cookie, JWTs, Identity-Provider-Access-/Refresh-Tokens und Keycloak-Secrets überschreiten die Plugin-Grenze nicht.

### UMA-Autorisierung

Geschützte Requests verwenden den `AuthorizeToken`-Guard. Whitelisted Ressourcen umgehen UMA; ressourcenbezogene Prüfungen leiten aus Benutzergruppen und Request-Queryparametern UMA-Berechtigungsclaims ab.

Read-/Write-/Delete-Scopes werden getrennt bewertet.

Die konkrete Zuordnung liegt in `authorization_lists` und ist damit deploymentabhängig.

## Sessions und Plugin-Session-Cleanup

Wenn eine Backend-Session entfernt oder ungültig wird, kann `UserApi` geladene Plugins über `PluginSessionContext` benachrichtigen.

`VariantFilter` implementiert `on_session_closed()` und löscht ausschließlich seinen eigenen sessionbezogenen SNV-Cache-Eintrag. Die Session-ID ist ein opaker Digest und nicht der Rohwert des Cookies.

Damit wird verhindert, dass Plugin-Cachezustand nach dem Entfernen einer Session weiterlebt, und Browser-Credentials erreichen die dynamischen Bibliotheken nicht.

## Konfiguration

Beim Startup wird die Hauptkonfiguration erwartet unter:

```text
$EZFBACKEND_HOME/deployment/config.json
```

Im Projekt existieren folgende Templates:

```text
Config/config.json
Config/config_dev.json
Config/config_dev_swagger.json
Config/config_prod.json
Config/config_test.json
```

### Wichtige Hauptkonfigurationsfelder

| Feld                                                                   | Zweck                                                                       |
| ---------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `authorization_lists`                                                  | Endpoint-Klassifikation für Whitelist- und ressourcenbasierte Autorisierung |
| `allowedOrigins`                                                       | exakte CORS-Allowlist                                                       |
| `servicelocation`                                                      | Pfadanteil für die Versionsermittlung                                       |
| `deploymentlocation`                                                   | Deployment-Pfad für Runtime-/Auth-Helfer                                    |
| `loglevel`                                                             | Log-Level                                                                   |
| `domain`                                                               | optionaler Cookie-Domainwert                                                |
| `secureCookie`                                                         | setzt `Secure` bei Cookies                                                  |
| `httpOnlyCookie`                                                       | setzt `HttpOnly` beim Session-Cookie                                        |
| `cookieExpireSeconds`                                                  | Lebensdauer von Session und Browser-Cookie                                  |
| `baseUrlExtension`                                                     | API-Präfix; Templates verwenden `/`                                         |
| `preferredidp`                                                         | optionaler Keycloak-IdP-Hint                                                |
| `oiidentitysource`                                                     | `keycloak`, `auto` oder LDAP-Boundary-Modus                                 |
| `oiallowinsecuretls`                                                   | bei `true` deaktivierte Zertifikatsprüfung; nur Entwicklung                 |
| `oiuserkeys`                                                           | semikolongetrenntes User-Claim-Mapping                                      |
| `oiusergroupkeys`                                                      | Claimname plus erlaubte Gruppen                                             |
| `oildapconfigurationendpoint`                                          | OIDC-Discovery für LDAP-/ADFS-Boundary                                      |
| `oikeycloakbase` / `oirealm`                                           | Keycloak-Adresse und Realm                                                  |
| `oiclientid` / `oiclientsecret`                                        | Confidential-Client-Credentials; sicher injizieren                          |
| `oiredirectendpoint`                                                   | exakte OIDC-Callback-URL                                                    |
| `oiuserinfo` / `oilogoutendpoint` / `oiauthendpoint` / Token-Endpoints | OIDC-Endpoint-Templates                                                     |
| `loginurl` / `redirectafterlogin`                                      | Login-/Frontend-Weiterleitungsziele                                         |
| `systemuser`                                                           | konfigurierte System-/Admin-Identität                                       |

Der Legacy-Key `function_modules` ist kein aktiver Bestandteil des Plugin-Dispatches mehr; REST-Zuordnung erfolgt ausschließlich über Plugin-Endpoint-Verträge.

### MolgenDB-Konfiguration

Das gestagte MolgenDB-Plugin erwartet:

```text
deployment/<debug-oder-release>/plugins/database/MolgenDB/
├── libMolgenDB.<ext>
├── config.json
└── database.ini
```

`config.json` beschreibt technische MSSQL-Eigenschaften wie Server, Port, TLS/Auth-Modus, Poolgröße und Placeholder-INI-Datei. `database.ini` enthält umgebungsspezifische Placeholderwerte.

Beide Datenbankdateien gehören bei enthaltenen Credentials nicht in die Versionsverwaltung.

## Build und Deployment

### Voraussetzungen

Mindestens benötigt werden:

- Rust/Cargo mit Rust-2024-Unterstützung
- nativer Linker und die für die Dependencies benötigten C/C++-Buildtools
- OpenSSL-Buildwerkzeuge für die nativen/vendored Dependencies
- ODBC-Runtime/Development-Pakete und ein passender SQL-Server-Treiber für die echte DB-Anbindung
- Docker nur für den Container-Workflow

Die Shell-Staging-Pipeline ist primär Unix-orientiert. Unter Linux wird `so`, unter macOS `dylib` als Dynamic-Library-Endung verwendet. Ein vollständiger Windows-Stagingpfad ist nicht vorhanden.

### Build-Umgebungsvariablen

```bash
export EZFBACKEND_HOME="$PWD"
export EZFBACKEND_SHAREDLIBS=so       # unter macOS: dylib
export EZFBACKEND_SWAGGERUI=1
```

### Build

Debug plus Release:

```bash
./run_make_dev.sh
```

Nur Release:

```bash
./run_make.sh
```

Direkte Cargo-Builds:

```bash
cargo build --workspace
cargo build --workspace --release
```

Manuelles Staging über `make.sh`:

```bash
./make.sh build
./make.sh build --release
```

Das Release-Skript setzt `login_required` fest; nur `run_make_dev.sh` und kann `no_login_required` wählen.

### Serverstart

Bevorzugter Einstieg ist der gesicherte Wrapper:

```bash
./02-ezf-backend.sh init
./02-ezf-backend.sh status
./02-ezf-backend.sh server
```

Wenn `EZFBACKEND_BINARY` nicht gesetzt ist, sucht der Wrapper in dieser Reihenfolge:

1. `deployment/release/run.sh`
2. `target/release/BackendSrv`
3. Root-Binary `BackendSrv`

Der Wrapper lädt das Rocket-Secret aus einer geschützten Datei und exportiert es nur für den Backend-Prozess.

### Docker

Die mitgelieferte `Docker/Dockerfile` baut den Service, staged Release-Artefakte, bereinigt das Container-Layout, exponiert Port `8081` und startet das Image mit einem langlebigen Kommando.

`Docker/Create_docker_image.sh` unterstützt Tagging und Push zu GHCR.

Die eingecheckten GitHub-Actions referenzieren aktuell `Docker/dockerfile_dev` und `Docker/dockerfile_prod`, diese Dateien sind im vorliegenden Archiv **nicht vorhanden**. Vor einer Nutzung als CI/CD-Gate müssen diese Workflows mit dem tatsächlichen Docker-Bestand abgeglichen werden.

## Administrative CLI

`BackendSrv` unterstützt über `02-ezf-backend.sh` geschützte Betriebsoperationen:

```bash
./02-ezf-backend.sh connect
./02-ezf-backend.sh sysuser
./02-ezf-backend.sh import patient.json process.json
./02-ezf-backend.sh import --dir ./import-data
./02-ezf-backend.sh import --template ./process-template.json
./02-ezf-backend.sh export ./export
./02-ezf-backend.sh export --template ./template-export
./02-ezf-backend.sh raw --plugins-catalog
```

Direkte CLI-Optionen sind unter anderem:

```text
--connect
--sysuser
--import <directory-or-file-list>
--export <directory>
--template
--dir
--swagger
--plugins-catalog
```

Betriebsoperationen benötigen das konfigurierte Rocket-Secret. Der Wrapper unterstützt eine geschützte Secret-Datei und lehnt interaktive Secret-Eingabe in den vorgesehenen Fällen ab.

## Caches und Laufzeitgrenzen

### VariantFilter-SNV-Cache

Standardwerte:

| Limit                       |  Standard |
| --------------------------- | --------: |
| Idle-TTL                    |  `30 min` |
| Maximale Sessions           |      `16` |
| geschätzter Resident-Memory | `256 MiB` |

Umgebungsüberschreibungen:

```text
VARIANT_FILTER_SNV_CACHE_TTL_SECS
VARIANT_FILTER_SNV_CACHE_MAX_SESSIONS
VARIANT_FILTER_SNV_CACHE_MAX_BYTES
```

Der Cache nutzt LRU-Eviction unter inaktiven Sessions. Ein aktiver Load wird niemals verdrängt; neuere Load-Generationen überholen ältere In-Flight-Publikationen.

### VariantFilter-Cache für Filterergebnisse

Standardwerte:

| Limit                       |  Standard |
| --------------------------- | --------: |
| Idle-TTL                    |  `10 min` |
| Maximale Sessions           |      `16` |
| geschätzter Resident-Memory | `128 MiB` |

Umgebungsüberschreibungen:

```text
VARIANT_FILTER_FILTERED_CACHE_TTL_SECS
VARIANT_FILTER_FILTERED_CACHE_MAX_SESSIONS
VARIANT_FILTER_FILTERED_CACHE_MAX_BYTES
```

### Plugin-Laufzeitgrenzen

| Variable                          | Standard | Bedeutung                                                                                            |
| --------------------------------- | -------: | ---------------------------------------------------------------------------------------------------- |
| `EZF_PLUGIN_CALL_TIMEOUT_MS`      |  `30000` | sichtbares Timeout eines Plugin-Calls                                                                |
| `EZF_PLUGIN_UNLOAD_TIMEOUT_MS`    |  `10000` | Wartezeit auf Quiescing aktiver Calls                                                                |
| `EZF_PLUGIN_LIFECYCLE_TIMEOUT_MS` |  `10000` | Timeout für `on_unload` / `destroy`                                                                  |
| `EZF_PLUGIN_WORKER_THREADS`       |     `16` | Host-Runtime-Worker pro Plugin; erhöht im Prozessmodus nicht die parallele Ausführung im Kindprozess |
| `EZF_PLUGIN_MAX_CONCURRENT_CALLS` |     `32` | maximale Zahl zugelassener Calls je Plugin, einschließlich wartender Calls                           |

Timeouts werden durch die Runtime begrenzt; Cancellation bleibt kooperativ.

## Tests

Das Repository enthält Unit-Tests im Workspace sowie dedizierte Dynamic-Library-Integrations-/Stress-Suiten.

Die wichtigsten PluginHost-Tests decken ab:

- reales Dynamic-Library-Load/Execute/Unload/Reload
- deterministische Discovery und kanonische Pfade
- Required-/Optional-Policies und Rollback
- persistenten Worker-Pool mit Kapazitätsgrenze
- parallele Plugin-Calls
- Caller-Timeouts mit kooperativer Cancellation
- Unload-Quiescing und Lifecycle-Reihenfolge
- Retry-Verhalten für `on_unload` / `destroy`
- Isolation von Plugin-Panics
- Health-/Readiness-Zustandswechsel
- Überschreitung der echten ABI-Grenze mit der Database-Capability
- Cancellation über die Datenbank-Plugin-Grenze
- Überlastschutz und Freigabe von Concurrency-Slots
- serialisierte Load-/Unload-/Reload-Operationen
- P2-Langläufer-, Soak- und Multi-Plugin-Stresstests

VariantFilter-Tests decken zusätzlich Session-Ownership, Cache-Cleanup, begrenzte Caches, Reihenfolge paralleler Load-Publikationen, SNV-Normalisierung/Validierung und die Endpoint-Migrationspfade ab.

Sinnvolle Befehle in einer vollständig ausgestatteten Rust-Umgebung:

```bash
cargo test --workspace
cargo test -p PluginHost --test dynamic_library_loader
cargo test -p PluginHost --test pluginhost_p2
cargo test -p VariantFilter
```

### Minimaler eigenständiger Plugin-Testhost

`PluginTestHost` stellt die CLI `ezf-plugin-test-host` bereit. Sie lädt genau eine Dynamic-Library über ihren Dateipfad in einer unabhängigen `PluginHostInstance`, validiert ABI V2 und Manifest, listet Endpunkte auf, führt einen JSON-Request aus und entlädt das Plugin wieder, ohne `BackendSrv` zu starten. Verwendet werden der In-Process-Executor und ein deterministischer Datenbank-Mock (leere Query-Ergebnisse, eine betroffene Zeile bei Execute-Aufrufen).

```bash
cargo run -p PluginTestHost -- inspect ./path/to/libdomain_plugin.so
cargo run -p PluginTestHost -- call ./path/to/libdomain_plugin.so --request PluginTestHost/examples/request.json
```

Details zum Request-JSON und zum Mock stehen in [`PluginTestHost/README.md`](PluginTestHost/README.md). Der Mock validiert kein echtes SQL-Verhalten; Live-Datenbanktests benötigen weiterhin eine isolierte Nicht-Produktionsumgebung mit passendem Schema.

## Betriebsrelevante Hinweise und bekannte Einschränkungen

### Aktuelle Repository-Konsistenzpunkte

1. Das Archiv enthält Credential-Material an mehreren Stellen. Vor Deployment oder Veröffentlichung müssen diese Daten rotiert und entfernt werden.
2. Die GitHub-Actions referenzieren Dockerfiles, die im aktuellen Archiv fehlen.
3. `deployment/` enthält im Archiv bereits gestagte API-Bibliotheken; für eine saubere Umgebung sollte das Runtime-Verzeichnis aus dem Quellstand neu aufgebaut werden.
4. Das Shell-Buildsystem ist Unix-orientiert und verändert Cargo-Manifeste in-place.
5. Release-Builds erzwingen derzeit `login_required`; eine konfigurierbare Auswahl gibt es nur im Development-Buildskript.

### Hinweise zur Plugin-Architektur

- Plugins müssen zur kompatiblen ABI-V2- und Manifestvertrag-Version gebaut sein.
- Layout-/Calling-Convention-Änderungen benötigen eine neue ABI-Version samt neuem Konstruktorsymbol; `InstantiateV2` darf nicht stillschweigend für inkompatible Layouts wiederverwendet werden.
- Plugin-Callbacks müssen Cancellation kooperativ beachten. Der Host kann beliebigen Plugin-Code nicht sicher gewaltsam abbrechen.
- Datenquellenauswahl erfolgt über Capability/Manifest. Application-Plugins sollten bei neutraler `DatabaseContracts`-Anbindung keine konkrete Datenbankimplementierung fest verdrahten.
- Die Legacy Function-/Protocol-Kompatibilität von ProcessTracker wurde entfernt; Endpoint-Verträge sind der einzige Dispatch-Vertrag.

### Logging

Die Logging-Konfiguration liegt in `Infrastructure`; Laufzeitkomponenten verwenden direkt die prozessweite `log`-Fassade. Datenbank- und Pluginzugriffe sind weiterhin im Quellcode instrumentiert. In produktiven Umgebungen sollten Log-Level und Log-Ziel an Betriebs- und Datenschutzanforderungen angepasst werden.

## Projektstruktur

```text
EZF-Backend/
├── BackendSrv/                 # Executable und CLI
├── UserApi/                    # Rocket, Auth-Guards, Sessions, statische/dynamische REST-API
├── UseCases/                   # Application Services und Ports
├── Infrastructure/             # Composition Root und konkrete Adapter
├── ApplicationConfig/          # Application-/Runtime-Konfiguration
├── DatabaseContracts/          # neutraler DB-Request/Response-Vertrag
├── PluginAbi/                  # C-kompatible ABI V2
├── PluginContracts/            # Plugin-SDK, Catalog, Endpoint-Vertrag
├── PluginHost/                 # Dynamic Loader + begrenzte Runtime
├── PluginTestHost/             # eigenständige CLI zum Testen eines Plugins ohne BackendSrv
├── Plugins/
│   ├── ProcessTracker/         # Prozess/Form/View/Dataset-Plugin
│   ├── VariantFilter/          # SNV Load/Cache/Filter-Plugin
│   └── Database/MolgenDB/      # MSSQL-Datenquellen-Plugin
├── Config/                     # Umgebungs-Templates
├── Docker/                     # Container-Werkzeuge
├── Queries/                    # SQL-Hilfsskripte
├── TestData/                   # Testdaten
├── docs/                       # Detaillierte Architektur-Dokumentation
├── odbc-rs/                    # lokales ODBC-Modul
├── welds*/                     # lokale ORM-Komponenten
├── run_make.sh
├── run_make_dev.sh
├── set_enviro.sh
└── 02-ezf-backend.sh
```

## Weiterführende Dokumentation

- [REST-API-Architektur](docs/REST_API_ARCHITECTURE_DE.md)
- [REST-API-Architektur (Englisch)](docs/REST_API_ARCHITECTURE.md)
- [Datenbank-Plugin-Architektur](docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
- [Datenbank-Plugin-Architektur (Englisch)](docs/DATABASE_PLUGIN_ARCHITECTURE.md)
- [Fachliche Ownership von PatientMaster](docs/PATIENT_MASTER_OWNERSHIP_DE.md)
- [PatientMaster domain ownership (English)](docs/PATIENT_MASTER_OWNERSHIP.md)
- [ProcessTracker-Plugin](Plugins/ProcessTracker/README_DE.md)
- [ProcessTracker-Plugin (Englisch)](Plugins/ProcessTracker/README.md)
- [VariantFilter-Plugin](Plugins/VariantFilter/README_DE.md)
- [VariantFilter-Plugin (Englisch)](Plugins/VariantFilter/README.md)
- [MolgenDB-Plugin](Plugins/Database/MolgenDB/README_DE.md)
- [MolgenDB-Plugin (Englisch)](Plugins/Database/MolgenDB/README.md)

## Lizenz

`EZF-Backend` steht unter **MIT OR Apache-2.0**, wie in den Workspace-Manifests deklariert.
