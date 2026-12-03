# EZF-Backend

Das EZF-Backend ist ein Rust-Service mit einer Rocket-basierten REST-API und dynamisch geladenen Plugins. Der Backend-Prozess verantwortet HTTP, Authentifizierung und Sessions, die Anwendungskomposition sowie die Plugin-Host-Instanz. Domain-Plugins besitzen ihre fachlichen Use Cases. Ein `DataSource`-Plugin verantwortet den konkreten Datenbanktreiber und dessen Connection-Lifecycle.

> **Quellcodeabgleich:** Diese README beschreibt den eingecheckten Quellstand. Die Plugin-Runtime liegt im Git-Submodul `Plugin-Platform`; das SDK ist darin als verschachteltes Git-Submodul eingebunden.

## Aktueller Quellstand

| Merkmal                                     | Aktueller Wert                                                            |
| ------------------------------------------- | ------------------------------------------------------------------------- |
| Root-Cargo-Workspace                        | `EZF-Backend`                                                             |
| Rust-Edition                                | 2024                                                                      |
| Workspace-/Backend-Paketversion             | `3.6.1`                                                                   |
| Plugin-Platform-Workspace-Version           | `1.0.17`                                                                  |
| Verschachtelte Plugin-SDK-Workspace-Version | `1.0.6`                                                                   |
| Plugin-ABI                                  | ABI V2 (`PLUGIN_ABI_VERSION_V2 = 2`)                                      |
| Logischer Plugin-Vertrag                    | `PLUGIN_CONTRACT_VERSION = 11` (Host akzeptiert Manifeste von v8 bis v11) |
| Host/Worker-IPC                             | Protokoll `1.0`                                                           |
| Standard-Runtime-Executor                   | `InProcess`                                                               |
| Standard-Limits je Plugin-Runtime           | 16 Worker-Threads, 32 zugelassene Calls, Queue-Kapazität 24               |
| Standard-API-Dispatchlimit                  | 32 zugelassene Calls pro API-Prozess                                      |

Diese Versionsnummern gehören zu unterschiedlichen Grenzen und dürfen nicht als eine gemeinsame Version interpretiert werden. Die Paketversionen der aktuell enthaltenen Plugins stehen weiter unten.

## Architektur und Quellcode-Abhängigkeiten

Die verbindlichen Abhängigkeitsregeln und ihre Regressionstests sind in den [Architekturregeln](docs/ARCHITECTURE_GUARDRAILS_DE.md) dokumentiert.

Das folgende Diagramm zeigt die wesentlichen Cargo-Komponenten und die in den Manifesten vorhandenen Abhängigkeitsrichtungen. Es ist eine Komponenten-/Abhängigkeitsansicht und kein Deploymentdiagramm.

```mermaid
flowchart TB
  subgraph APP[Backend-Anwendung]
    BS["BackendSrv<br/>Composition Root und CLI"]
    UA["UserApi<br/>Rocket, statische und dynamische REST-API"]
    INF["Infrastructure<br/>Database Bridge, Identity- und DataTransfer-Adapter"]
    UC["UseCases<br/>UserIdentity und DataTransfer"]
    AC["ApplicationConfig<br/>MainConfig und Pfad-Helper"]
    PDC["ProcessDatasetContracts<br/>fachlicher Prozess-Dataset-Integrationsvertrag"]
    BS --> UA
    BS --> INF
    BS --> UC
    BS --> AC
    UA --> UC
    UA --> AC
    INF --> UC
    INF --> AC
    INF --> PDC
  end

  subgraph PLATFORM[Plugin-Platform-Workspace]
    PH["PluginHost<br/>PluginHostInstance und PluginManager"]
    EC["PluginExecutionCore<br/>ABI-V2-Library-Ausführung"]
    IPC["PluginIpc<br/>versionierte begrenzte Frames"]
    PW["PluginWorker<br/>ezf-plugin-worker Binary"]
    PTH["PluginTestHost<br/>ezf-plugin-test-host Binary"]
    FC["FilterContracts<br/>neutrales Filter-/Query-Modell"]
    PH --> EC
    PH --> IPC
    PW --> EC
    PW --> IPC
    PTH --> PH
  end
  BS --> PH
  UA --> PH
  INF --> PH

  subgraph SDK[Plugin-SDK verschachteltes Git-Submodul; eigener Cargo-Workspace]
    PC["PluginContracts<br/>generische Plugin-Verträge"]
    ABI["PluginAbi<br/>C-kompatible ABI V2"]
    DC["DatabaseContracts<br/>typisierte Datenbank-Requests/Responses"]
    PC --> ABI
    PC --> DC
  end
  UA --> PC
  PH --> PC
  PH --> ABI
  PH --> DC
  EC --> ABI
  PW --> ABI
  PW --> DC
  PTH --> PC
  PTH --> ABI
  PTH --> DC
  INF --> PC
  INF --> ABI
  INF --> DC

  subgraph DOMAIN[Dynamische Plugin-Bibliotheken]
    PM["PatientMaster<br/>Domain"]
    PT["ProcessTracker<br/>Domain"]
    VF["VariantFilter<br/>Domain"]
    MDB["MolgenDB<br/>DataSource"]
  end
  PM --> PC
  PM --> DC
  PM --> FC
  PT --> PC
  PT --> DC
  PT --> FC
  PT --> PDC
  VF --> PC
  MDB --> PC
  MDB --> DC
```

Die Platform-Crates bilden ein eigenes Cargo-Workspace im Submodul `Plugin-Platform`. Das Backend-Root-Workspace führt `PluginWorker` zusätzlich als Build-Mitglied; das verschachtelte `Plugin-SDK` bleibt ein eigener Workspace. `ProcessDatasetContracts` gehört zum Backend-Anwendungsworkspace und wird ausschließlich vom Backend-Adapter und der Implementierung der Prozess-Dataset-Fähigkeit geteilt. Die Pfeile zeigen direkte interne Crate-Abhängigkeiten, nicht die Runtime-Ownership oder das dynamische Laden von Plugins.

### Bedeutung der Grenzen

| Komponente                | Verantwortung im aktuellen Quellstand                                                                                                                                       |
| ------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `BackendSrv`              | Anwendungskomposition, CLI-Operationen sowie Startup- und Shutdown-Orchestrierung. Er erzeugt eine explizite `PluginHostInstance` und reicht sie an die Konsumenten weiter. |
| `UserApi`                 | Rocket-Routen, Authentifizierungs-Guards, Session-/Cookie-Policy, statische Endpunkte, manifestgesteuerte dynamische Routen, OpenAPI und Readiness-Endpunkte.               |
| `Infrastructure`          | Registriert den Datenbank-Callback am Host, stellt die Database-Capability-Bridge bereit und implementiert UserIdentity-/DataTransfer-Adapter.                              |
| `UseCases`                | Enthält aktuell Use Cases für `UserIdentity` und `DataTransfer`; die Patientenstammdaten-Use-Cases liegen im Plugin `PatientMaster`.                                        |
| `ApplicationConfig`       | Definiert `MainConfig` und Pfad-Helper. Es ist kein globaler Runtime-Konfigurationsspeicher.                                                                                |
| `ProcessDatasetContracts` | Anwendungsbezogener Integrationsvertrag für Prozess-Datasets, geteilt zwischen Infrastructure und dem Provider; bewusst außerhalb des Plugin-SDK.                           |
| `PluginHost`              | Verwaltet Registry, Katalog, Endpoint-Index, DataSource-Auswahl, Lifecycle und Runtime-Calls einer Host-Instanz.                                                            |
| `PluginExecutionCore`     | Gemeinsamer ABI-V2-Kern für Konstruktion, Aufrufe und Buffer-Verarbeitung dynamischer Bibliotheken.                                                                         |
| `PluginIpc`               | Protokolltypen und begrenzte Framing-Helfer; startet keine Prozesse und lädt keine Plugins.                                                                                 |
| `PluginWorker`            | Separates ausführbares Programm `ezf-plugin-worker` für den Process-Executor.                                                                                               |
| `PluginTestHost`          | Eigenständiges CLI zum Inspizieren und Testen eines Plugins ohne Start von `BackendSrv`.                                                                                    |
| `Plugin-SDK`              | Öffentliche Plugin-Verträge und ABI-Definitionen im verschachtelten Git-Submodul `Plugin-Platform/Plugin-SDK` mit eigenem Cargo-Workspace.                                  |

Das SDK liegt im verschachtelten Git-Submodul `Plugin-Platform/Plugin-SDK` und besitzt einen eigenen Cargo-Workspace. Das Backend verwendet die SDK-Crates über lokale Path-Dependencies. `Plugin-Platform` ist selbst ein Git-Submodul mit eigenem Cargo-Workspace; das Root-Manifest schließt das Plattformverzeichnis von der automatischen Workspace-Erkennung aus. Ein Root-`[patch]` leitet die SDK-Git-Abhängigkeit von `VariantFilter` auf denselben lokalen SDK-Checkout um.

Die Root-Git-Submodule sind `Plugin-Platform` und `Plugins/VariantFilter`; `Plugin-Platform` enthält das verschachtelte `Plugin-SDK`-Submodul. `VariantFilter/Cargo.toml` deklariert `PluginContracts` über dessen Git-Repository, damit VariantFilter unabhängig gebaut werden kann. Innerhalb des Backend-Root-Workspaces leitet der `[patch]`-Eintrag diese Abhängigkeit auf `Plugin-Platform/Plugin-SDK/PluginContracts` um; dieses lokale Crate verwendet wiederum Pfadabhängigkeiten zu seinen Geschwister-Crates `DatabaseContracts` und `PluginAbi`. Das Backend-Workspace löst die SDK-Verträge damit über eine einzige lokale Quelle auf, während das eigenständige VariantFilter-Manifest separat nutzbar bleibt.

## Anwendungskomposition und Startup

`BackendSrv/src/main.rs` ist der Composition Root. Die aktuelle Reihenfolge:

1. CLI-Argumente parsen und validieren; operative CLI-Kommandos bei Bedarf autorisieren.
2. Umgebungsvariablen in `BackendSrv/src/plugin_host_config.rs` in eine typisierte `PluginHostConfig` übersetzen.
3. Eine `Arc<PluginHostInstance>` aus dieser Konfiguration erzeugen.
4. `Infrastructure::MainSetup::prepare_startup` aufrufen. Dort werden der Datenbank-Executor- und Free-Buffer-Callback an dieser Host-Instanz registriert und `deployment/config.json` als `MainConfig` geladen.
5. Dieselbe Host-Instanz an CLI-Operationen oder den API-Start übergeben. Der API-State erhält Konfiguration und Abhängigkeiten explizit.

`PluginHostConfig` enthält `plugin_root`, `PluginRuntimeConfig`, Executor-Auswahl und `ProcessExecutorConfig`. `PluginHost` liest weder `ApplicationConfig` noch Umgebungsvariablen oder eine globale Factory. Die Übersetzung der Backend-Umgebung in typisierte Runtime-Konfiguration liegt in `BackendSrv`.

### Plugin-Laden und Aufbau der API-Routen

```mermaid
flowchart TD
  A[BackendSrv Composition Root] --> B[PluginHostConfig aus Umgebung aufbauen]
  B --> C[PluginHostInstance erzeugen]
  C --> D[Infrastructure registriert Database Callback]
  D --> E{API-Start?}
  E -->|ja| F[BackendSrv lädt zuerst DataSource-Plugins]
  F --> G[BackendSrv lädt Domain-Plugins]
  G --> H[AppState aufbauen; UserApi erhält den geladenen Host]
  H --> I[Rocket-Routen und OpenAPI aus der aktiven Registry aufbauen]
  I --> J[API starten]
  J --> K[/healthz Liveness]
  J --> L[/readyz vollständige Readiness plus SELECT 1]
  J --> M[Rocket-Fairing markiert AppState als herunterfahrend]
  M --> N[BackendSrv wartet auf den API-Thread]
  N --> O[BackendSrv führt den einmaligen geordneten Plugin-Shutdown aus]
  E -->|nein| P[CLI-Operationen laden bei Bedarf eine DataSource]
  P --> O
```

BackendSrv besitzt die Plugin-Discovery. DataSource-Bibliotheken werden unter jedem direkten Unterverzeichnis von `<plugin_root>/database` geladen, bevor die API-/Domain-Bibliotheken direkt im konfigurierten Plugin-Root mit `PluginLoadPolicy::optional_all()` geladen werden. Optionale Ladefehler werden protokolliert; die Startfreigabe verlangt dennoch die konfigurierte API-Endpunktmenge, gesunde Endpunkt-Provider und eine eindeutige DataSource-Auswahl.

Der Host-Katalog entsteht aus den Plugin-Manifesten. `PluginRouteFactory` erstellt pro Manifest-Endpunkt eine Rocket-Route und erweitert OpenAPI aus denselben Deskriptoren. Der Plugin-Pfad ist relativ zum konfigurierten `MainConfig.baseUrlExtension`; Plugins dürfen diesen Anwendungsprefix nicht in ihre Manifest-Pfade einbauen.

## Gemeinsamer Dataset-Transfer-Vertrag

`Contracts/ProcessDataset/src/DatasetTransferContract.rs` definiert den anwendungsbezogenen Integrationsvertrag für Prozess-Dataset-Transfers. Er wird von `Infrastructure` und der Komponente verwendet, die diese Fähigkeit implementiert. Er enthält Operationskennungen, aktuelle Routenbindungen, Query-Parameter, Response-Wire-Typen und numerische Ergebnisse, Base64-/JSON-Kodierung und die unabhängige logische Vertragsversion `DATASET_TRANSFER_CONTRACT_VERSION = 1`. Er liegt bewusst außerhalb von `Plugin-Platform` und `Plugin-SDK`; das generische SDK kennt weder Anwendungsrouten noch Prozess-Dataset-Semantik oder konkrete Plugin-Namen.

Die bestehenden Query-basierten Routen bleiben kompatibel. Vom Backend erzeugte Aufrufe senden `contractVersion=1`; ältere direkte Aufrufer ohne `contractVersion` werden als Version 1 behandelt. Unbekannte oder ungültige Versionen werden mit HTTP 400 abgewiesen. Import-/Export-Erfolgsantworten bleiben JSON-Zahlen; Fehler verwenden weiterhin den Standardvertrag `PluginEndpointError`.

## HTTP-Oberfläche und Route-Mounts

Die API verwendet zwei Mount-Punkte. Authentifizierungs- sowie Liveness-/Readiness-Routen werden unter `/` gemountet. Für Frontend-Hilfsrouten, dynamische Plugin-Routen und OpenAPI wird der normalisierte Wert aus `MainConfig.baseUrlExtension` verwendet (im Folgenden `<base>`). Beim Standardwert `/` fallen beide Mount-Punkte zusammen.

| Mount         | Methode und Pfad                                          | Verhalten laut Quellcode                                                                                                                        |
| ------------- | --------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `/`           | `GET /login`                                              | OIDC-Login-Einstieg; in einem Debug-Build mit `component-test-auth` bedient dieselbe URL die synthetische Component-Test-Login-Implementierung. |
| `/`           | `GET /logout`, `GET /redirect`, `GET /isAuthenticated`    | Authentifizierungs- und Session-Ablauf.                                                                                                         |
| `/`           | `GET /healthz`, `GET /readyz`                             | Liveness und vollständige Readiness.                                                                                                            |
| `/`           | `OPTIONS /<_..>`                                          | CORS-Preflight-Catch-all.                                                                                                                       |
| `<base>`      | `GET /getlogout`                                          | Frontend-Logout-Helper; die Source-Route ist vollständig kleingeschrieben.                                                                      |
| `<base>`      | `GET /getLogoutUrl`, `GET /version`, `GET /pluginCatalog` | Logout-URL, Backend-Version und authentifizierter Katalog der Domain-Plugins.                                                                   |
| `<base>`      | `GET /getLoginUrl`, `POST /persistLogFromUi`              | Statische, in OpenAPI beschriebene Operationen.                                                                                                 |
| `<base>`      | Plugin-Manifest-Routen                                    | Dynamisch aus den Manifesten geladener Domain-Plugins erzeugt.                                                                                  |
| `<base>`      | `GET /openapi.json`                                       | Generiertes OpenAPI-Dokument.                                                                                                                   |
| `<base>/docs` | Swagger UI                                                | Wird nur eingebunden, wenn Swagger beim API-Start aktiviert ist.                                                                                |

Die Groß-/Kleinschreibung der Pfade ist relevant. Insbesondere lautet der Helper im aktuellen Quellcode `GET /getlogout` (vollständig kleingeschrieben); die beiden anderen Logout-Pfade heißen `/logout` und `/getLogoutUrl`.

## Dynamischer Request-Pfad und Database Capability

```mermaid
flowchart TD
  C[HTTP-Client] --> R[Rocket-Route aus PluginManifest]
  R --> AU[AuthorizeToken Guard]
  AU --> PR[PluginPrincipal erzeugen]
  PR --> V[Content-Type und begrenzten Request-Body validieren]
  V --> G[API-Dispatch-Semaphor in AppState]
  G --> S[Tokio spawn_blocking]
  S --> H[Endpoint-Index der PluginHostInstance]
  H --> X{PluginExecutorSelection}
  X -->|InProcess| IC[PluginExecutionCore im Backend-Prozess]
  X -->|Process auf Unix| PI[PluginIpc-Frames]
  PI --> W[ezf-plugin-worker]
  W --> PC[PluginExecutionCore im Worker]
  IC --> D[Domain-Plugin-Handler]
  PC --> D
  D --> A[Plugin API / Application / Adapter]
  A --> DB[DatabaseContracts-Request über Host-Capability]
  DB --> DS[Ausgewählte DataSource des PluginHost]
  DS --> MDB[MolgenDB DataSource]
  MDB --> SQL[Welds / Tiberius Connector und MSSQL-Pool]
  SQL --> MSSQL[(Microsoft SQL Server)]
```

Es gibt zwei voneinander unabhängige Admission-Grenzen:

- `AppState` besitzt ein API-weites Semaphor (`EZF_API_PLUGIN_DISPATCH_CAPACITY`, Standard `32`, Maximum `4096`). Bei voller Belegung wird ein Request abgewiesen, bevor ein weiterer Blocking-Task in Tokio eingestellt wird.
- Jede Plugin-Runtime besitzt eine eigene `PluginRuntimeConfig`: Call-Timeout, Unload-/Lifecycle-Timeouts, Host-Worker-Threads, maximale Anzahl zugelassener Calls und Queue-Kapazität. Defaults sind 30 s, 10 s, 10 s, 16 Threads, 32 zugelassene Calls und Queue-Kapazität 24.

Im In-Process-Modus können Plugin-Calls innerhalb der Worker- und Admission-Limits parallel laufen. Der aktuelle Process-Executor verwendet einen Worker-Prozess und einen Single-Flight-IPC-Aufrufpfad; mehr `worker_threads` erhöhen daher nicht die parallele Ausführung innerhalb dieses einen Child-Prozesses. Der Process-Executor verwendet derzeit Unix-Domain-Sockets und wird auf Unix-Zielen unterstützt.

Die Database Capability wird von `PluginHostInstance` anhand der geladenen Plugins mit Manifest-Kind `DataSource` ausgewählt. Die aktuelle Komposition erwartet genau ein solches Plugin. Domain-Plugins übermitteln `DatabaseContracts`-Requests über die Host-Capability; sie linken nicht gegen MolgenDB und bauen keine eigene MolgenDB-Verbindung auf.

## Plugin-Inventar

| Plugin           | Paketversion | Typ          | Aufgabe                                                                                                                       |
| ---------------- | -----------: | ------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| `PatientMaster`  |      `0.5.4` | `Domain`     | Patientenliste, Anzahl und Persistierung. Es ist der fachliche Eigentümer der Patientenstammdaten-Use-Cases.                  |
| `ProcessTracker` |      `2.0.4` | `Domain`     | Prozessdefinitionen, Patientenprozessinstanzen, Formulare, Views, Dataset-Import/-Export und rekursive Formularpersistierung. |
| `VariantFilter`  |     `0.9.94` | `Domain`     | Sessionbezogenes Laden und Filtern von SNV-Daten.                                                                             |
| `MolgenDB`       |      `2.1.0` | `DataSource` | MSSQL-Implementierung des neutralen Datenbankvertrags.                                                                        |

Plugin-Endpunkte werden dynamisch registriert. Die API-Startup-Readiness-Prüfung validiert die erforderlichen Methoden-/Pfadverträge und den Health-Zustand der zugehörigen Plugins. Beide Prozessbaum-Routen (`GET /getTreeByProcessId` und `GET /getTreeByProcessValueId`) sind beim Startup erforderlich.

### Ausgewählte beim API-Startup erforderliche Methoden-/Pfadverträge

| Plugin         | Erforderliche Routen                                                                                                                                                                                                                                                                                                                                                                               |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| PatientMaster  | `GET /getTableRowCount`, `GET /getPatientList`, `POST /persistPatient`                                                                                                                                                                                                                                                                                                                             |
| ProcessTracker | `GET /getTreeByProcessId`, `GET /getTreeByProcessValueId`, `GET /getProcessListById`, `GET /getProcessById`, `GET /getFormById`, `GET /getRecursiveFormById`, `GET /getFieldExtension`, `GET /getViewByProcessIdRowCount`, `GET /getViewByProcessId`, `GET /exportDataset`, `POST /importDataset`, `POST /persistProcessTemplate`, `POST /persistProcessForm`, `POST /persistRecursiveProcessForm` |

Die erforderliche Menge wird über HTTP-Methode und Pfad im Katalog geprüft, nicht über einen fest codierten Plugin-Namen. Zusätzlich wird der Health-Zustand jedes Plugins geprüft, das eine dieser Routen bereitstellt.

## Health, Readiness und Shutdown

- `GET /healthz` ist ein öffentlicher Liveness-Endpunkt und liefert `ok`. Er führt keinen Datenbank-Probeaufruf aus.
- `GET /readyz` prüft das Vorhandensein der erforderlichen Routen, den Health-Zustand ihrer Provider und eine Live-Datenbankprüfung über die ausgewählte DataSource. Der Probeaufruf führt `SELECT 1` aus und erwartet genau eine Zeile. Bei vorübergehender Nichterreichbarkeit der Datenbank liefert der Endpunkt `503`; ein späterer Probeaufruf kann ohne Neustart der API wieder erfolgreich sein.
- Beim Startup werden API-/Plugin-Komposition und DataSource-Kardinalität geprüft. Die tatsächliche SQL-Verbindung wird bewusst erst über `/readyz` geprüft.
- Das API-Lifecycle-Fairing markiert `AppState` beim Rocket-Shutdown als herunterfahrend; es entlädt keine Plugins. `BackendSrv` wartet auf den Rocket-Thread und führt den einmaligen, abhängigkeitsgerechten Plugin-Shutdown aus. API- und CLI-Ausführung verwenden denselben Cleanup-Pfad.

## Plugin-Artefaktstruktur

Die Build-/Deployment-Skripte und der aktuelle Deployment-Baum verwenden folgende Struktur (die Bibliothekserweiterung hängt vom Betriebssystem ab):

```text
deployment/
├── config.json
├── debug/
│   └── plugins/
│       ├── libPatientMaster.<dylib|so|dll>
│       ├── libProcessTracker.<dylib|so|dll>
│       ├── libVariantFilter.<dylib|so|dll>
│       └── database/
│           └── MolgenDB/
│               ├── libMolgenDB.<dylib|so|dll>
│               ├── config.json
│               └── database.ini
└── release/
    └── plugins/ ...
```

Der Standard-Plugin-Root wird von `ApplicationConfig::plugin_root_dir()` aus `EZFBACKEND_HOME` und dem Build-Profil abgeleitet (`deployment/debug/plugins` oder `deployment/release/plugins`). `EZF_PLUGIN_ROOT` überschreibt diesen Pfad am Backend-Composition-Root. MolgenDBs `config.json` und `database.ini` müssen neben der Plugin-Bibliothek liegen, da das Plugin sein eigenes Verzeichnis über die Host Services ermittelt.

## Build und Tests

Alle Befehle werden im Repository-Root ausgeführt. Vor dem Build müssen beide Git-Submodule initialisiert werden:

```bash
git submodule update --init --recursive
```

Nützliche paketbezogene Befehle:

Der Backend-Root-Workspace verwendet die Root-`Cargo.lock`. `Plugin-Platform` ist ein separater Cargo-Workspace mit eigener `Plugin-Platform/Cargo.lock`; das verschachtelte `Plugin-SDK` ist von beiden Workspaces ausgeschlossen und besitzt einen eigenen Workspace. Bei Änderungen an Dependencies oder SDK-Quellpins muss die Lockdatei des jeweils geänderten Workspaces neu erzeugt und geprüft werden; anschließend den Dependency-Graph mit `cargo tree -d` kontrollieren. CI- und Release-Builds des Root-Workspaces sollen `--locked` verwenden; Docker-Builds sollen kein `cargo update` ausführen. Die Lockfiles unter `Infrastructure/`, `UseCases/` und `UserApi/` werden bei Aufrufen aus dem Backend-Root-Workspace nicht verwendet.

```bash
# Backend-Binary und Abhängigkeiten
cargo build -p BackendSrv --locked

# Dynamische Plugin-Bibliotheken
cargo build -p PatientMaster -p ProcessTracker -p MolgenDB -p VariantFilter --locked

# Process-Worker (ist auch Mitglied des Backend-Root-Workspaces)
cargo build -p PluginWorker --locked

# Der eigenständige PluginTestHost gehört zum separaten Plugin-Platform-Workspace
cargo build --manifest-path Plugin-Platform/Cargo.toml -p PluginTestHost --locked

# Tests des Backend-Root-Workspaces
cargo test --workspace --locked

# Tests des Platform-Workspaces (aus dem Backend-Root)
cargo test --manifest-path Plugin-Platform/Cargo.toml --workspace --locked
```

Einige Integrationstests sind absichtlich ignoriert, solange keine bereitgestellten Plugin-Bibliotheken und keine erreichbare MSSQL-Datenbank verfügbar sind. MolgenDB-Tests, die nur Config-Parsing und Placeholder-Auflösung prüfen, benötigen keine Produktivdatenbank. Jedes dynamische Plugin wird als `cdylib` gebaut; die Deployment-Skripte kopieren die Bibliotheken und pluginlokalen Konfigurationsdateien in die oben dargestellte Struktur.

Die wiederverwendbaren Runtime-Komponenten sind in der [Plugin-Platform-Übersicht](Plugin-Platform/README_DE.md) beschrieben. Der eigenständige Testhost gehört zu diesem separaten Workspace; siehe [`PluginTestHost/README_DE.md`](Plugin-Platform/PluginTestHost/README_DE.md). Er unterstützt `inspect`, `call` und szenariobasierte `test`-Kommandos, Datenbank-Mocks sowie einen explizit konfigurierten Live-DataSource-Modus.

## Aktuelle Hinweise zu Quellcode-/Vertragsabweichungen

Die folgenden Punkte beschreiben den Ist-Zustand im Quellcode und sind nicht als gewünschtes API-Design zu verstehen:

1. **Abweichender PatientMaster-Request-Body-Vertrag:** `Plugins/PatientMaster/src/Api/mod.rs` beschreibt und zeigt für `POST /persistPatient` derzeit ein Payload vom Typ `LoadRequest { patient_ids }`; der Handler deserialisiert dagegen `WrapupPatient` mit `is_new` und `patient_core`. Das Deserialisierungsverhalten des Handlers ist die tatsächlich ausgeführte Implementierung; sowohl Body-Beschreibung als auch Beispiel im Manifest müssen im Quellcode korrigiert werden.
2. **ProcessTracker-Export-/Import-Query-Verarbeitung:** `GET /exportDataset` ist mit dem GET-Deskriptor und `POST /importDataset` mit dem POST-Helper registriert. Beide Handler beziehen `path` bzw. `data` aktuell aus dem `query`-Vertrag und deserialisieren `request.body` nicht; Aufrufer müssen daher den Query-basierten Handler-Vertrag verwenden.
3. **SDK-Quellidentität:** Der Root-Workspace leitet die gepinnte Git-Abhängigkeit von `VariantFilter` auf das ausgecheckte SDK-Submodul um. Bei SDK-Updates müssen das verschachtelte SDK-Submodul und der unveränderliche `VariantFilter`-Pin gemeinsam aktualisiert und anschließend die Backend-Root-`Cargo.lock` neu erzeugt und geprüft werden. Der separate Plugin-Platform-Workspace verwendet `Plugin-Platform/Cargo.lock`.
4. **Datenbank-Konfigurationsfelder:** `MolgenDB` deserialisiert mehrere Kompatibilitäts-/Konfigurationsfelder, die im aktuellen Connector-Pfad nicht verwendet werden. Eine feldgenaue Beschreibung steht in [`Plugins/Database/MolgenDB/README.md`](Plugins/Database/MolgenDB/README.md).

## Weiterführende Dokumentation

- [REST-API-Architektur](docs/REST_API_ARCHITECTURE_DE.md)
- [Datenbank-Plugin-Architektur](docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
- [Domain-Plugin-Kochbuch](docs/DOMAIN_PLUGIN_COOKBOOK_DE.md)
- [Component-Test-Authentifizierung](docs/COMPONENT_TEST_AUTH.md)
- [ProcessTracker-Plugin](Plugins/ProcessTracker/README_DE.md)
- [PatientMaster-Plugin](Plugins/PatientMaster/README_DE.md)
- [MolgenDB-DataSource-Plugin](Plugins/Database/MolgenDB/README_DE.md)
- [Plugin-Platform](Plugin-Platform/README_DE.md)
- [Plugin-SDK](Plugin-Platform/Plugin-SDK/README_DE.md)
- [Eigenständiger PluginTestHost](Plugin-Platform/PluginTestHost/README_DE.md)
- [Plugin-Worker](Plugin-Platform/PluginWorker/README_DE.md)
