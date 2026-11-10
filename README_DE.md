# EZF-Backend

Das EZF-Backend ist ein Rust-Service mit einer Rocket-basierten REST-API und dynamisch geladenen Plugins. Der Backend-Prozess verantwortet HTTP, Authentifizierung und Sessions, die Anwendungskomposition sowie die Plugin-Host-Instanz. Domain-Plugins besitzen ihre fachlichen Use Cases. Ein `DataSource`-Plugin verantwortet den konkreten Datenbanktreiber und dessen Connection-Lifecycle.

> **Quellcodeabgleich:** Diese README beschreibt den eingecheckten Quellstand. Die Plugin-Runtime liegt im Git-Submodul `Plugin-Platform`; das SDK ist darin als verschachteltes Git-Submodul eingebunden.

## Aktueller Quellstand

| Merkmal                                     | Aktueller Wert                                                                         |
| ------------------------------------------- | -------------------------------------------------------------------------------------- |
| Root-Cargo-Workspace                        | `EZF-Backend`                                                                          |
| Rust-Edition                                | 2024                                                                                   |
| Workspace-/Backend-Paketversion             | `3.5.7`                                                                                |
| Plugin-Platform-Workspace-Version           | `1.0.3`                                                                                |
| Verschachtelte Plugin-SDK-Workspace-Version | `1.0.2`                                                                                |
| Plugin-ABI                                  | ABI V2 (`PLUGIN_ABI_VERSION_V2 = 2`)                                                   |
| Logischer Plugin-Vertrag                    | `PLUGIN_CONTRACT_VERSION = 9` (Host akzeptiert ältere v8-Manifeste ohne `description`) |
| Host/Worker-IPC                             | Protokoll `1.0`                                                                        |
| Standard-Runtime-Executor                   | `InProcess`                                                                            |
| Standard-Limits je Plugin-Runtime           | 16 Worker-Threads, 32 zugelassene Calls, Queue-Kapazität 24                            |
| Standard-API-Dispatchlimit                  | 32 zugelassene Calls pro API-Prozess                                                   |

Diese Versionsnummern gehören zu unterschiedlichen Grenzen und dürfen nicht als eine gemeinsame Version interpretiert werden. Die Paketversionen der aktuell enthaltenen Plugins stehen weiter unten.

## Architektur und Quellcode-Abhängigkeiten

Das folgende Diagramm zeigt die wesentlichen Cargo-Komponenten und die in den Manifesten vorhandenen Abhängigkeitsrichtungen. Es ist eine Komponenten-/Abhängigkeitsansicht und kein Deploymentdiagramm.

```mermaid
flowchart TB
  subgraph APP[Backend-Anwendung]
    BS["BackendSrv<br/>Composition Root und CLI"]
    UA["UserApi<br/>Rocket, statische und dynamische REST-API"]
    INF["Infrastructure<br/>Database Bridge, Identity- und DataTransfer-Adapter"]
    UC["UseCases<br/>UserIdentity und DataTransfer"]
    AC["ApplicationConfig<br/>MainConfig und Pfad-Helper"]
    FC["FilterContracts<br/>Filter-Anfragemodell"]
    BS --> UA
    BS --> INF
    BS --> UC
    BS --> AC
    UA --> INF
    UA --> UC
    UA --> AC
    UA --> FC
    UC --> FC
    INF --> UC
    INF --> AC
  end

  subgraph RUNTIME[Runtime-Crates im Root-Workspace]
    PH["PluginHost<br/>PluginHostInstance und PluginManager"]
    EC["PluginExecutionCore<br/>ABI-V2-Library-Ausführung"]
    IPC["PluginIpc<br/>versionierte begrenzte Frames"]
    PW["PluginWorker<br/>ezf-plugin-worker Binary"]
    PH --> EC
    PH --> IPC
    PW --> EC
    PW --> IPC
  end
  subgraph TOOLS[Eigenständiges Entwicklerwerkzeug]
    PTH["PluginTestHost<br/>ezf-plugin-test-host Binary"]
  end
  BS --> PH
  UA --> PH
  INF --> PH
  PTH --> PH

  subgraph SDK[Plugin-SDK verschachteltes Git-Submodul; eigener Cargo-Workspace]
    PC["PluginContracts<br/>Manifest-, Endpoint- und Host-Service-Verträge"]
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
  PW --> PC
  PW --> ABI
  PW --> DC
  PTH --> PC
  PTH --> ABI
  PTH --> DC
  INF --> PC
  INF --> ABI
  INF --> DC

  subgraph PLUGINS[Dynamische Plugin-Bibliotheken]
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
  VF --> PC
  MDB --> PC
  MDB --> DC
```

### Bedeutung der Grenzen

| Komponente            | Verantwortung im aktuellen Quellstand                                                                                                                                       |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `BackendSrv`          | Anwendungskomposition, CLI-Operationen sowie Startup- und Shutdown-Orchestrierung. Er erzeugt eine explizite `PluginHostInstance` und reicht sie an die Konsumenten weiter. |
| `UserApi`             | Rocket-Routen, Authentifizierungs-Guards, Session-/Cookie-Policy, statische Endpunkte, manifestgesteuerte dynamische Routen, OpenAPI und Readiness-Endpunkte.               |
| `Infrastructure`      | Registriert den Datenbank-Callback am Host, stellt die Database-Capability-Bridge bereit und implementiert UserIdentity-/DataTransfer-Adapter.                              |
| `UseCases`            | Enthält aktuell Use Cases für `UserIdentity` und `DataTransfer`; die Patientenstammdaten-Use-Cases liegen im Plugin `PatientMaster`.                                        |
| `ApplicationConfig`   | Definiert `MainConfig` und Pfad-Helper. Es ist kein globaler Runtime-Konfigurationsspeicher.                                                                                |
| `PluginHost`          | Verwaltet Registry, Katalog, Endpoint-Index, DataSource-Auswahl, Lifecycle und Runtime-Calls einer Host-Instanz.                                                            |
| `PluginExecutionCore` | Gemeinsamer ABI-V2-Kern für Konstruktion, Aufrufe und Buffer-Verarbeitung dynamischer Bibliotheken.                                                                         |
| `PluginIpc`           | Protokolltypen und begrenzte Framing-Helfer; startet keine Prozesse und lädt keine Plugins.                                                                                 |
| `PluginWorker`        | Separates ausführbares Programm `ezf-plugin-worker` für den Process-Executor.                                                                                               |
| `PluginTestHost`      | Eigenständiges CLI zum Inspizieren und Testen eines Plugins ohne Start von `BackendSrv`.                                                                                    |
| `Plugin-SDK`          | Öffentliche Plugin-Verträge und ABI-Definitionen im verschachtelten Git-Submodul `Plugin-Platform/Plugin-SDK` mit eigenem Cargo-Workspace.                                  |

Das SDK liegt im verschachtelten Git-Submodul `Plugin-Platform/Plugin-SDK` und besitzt einen eigenen Cargo-Workspace. Das Backend verwendet die SDK-Crates über lokale Path-Dependencies. `Plugin-Platform` ist selbst ein Git-Submodul mit eigenem Cargo-Workspace; das Root-Manifest schließt das Plattformverzeichnis von der automatischen Workspace-Erkennung aus. Ein Root-`[patch]` leitet die SDK-Git-Abhängigkeit von `VariantFilter` auf denselben lokalen SDK-Checkout um.

Die Root-Git-Submodule sind `Plugin-Platform` und `Plugins/VariantFilter`; `Plugin-Platform` enthält das verschachtelte `Plugin-SDK`-Submodul auf Commit `e7053b0e59b3345c006fcff4fa663eee3cc588d5`. `VariantFilter/Cargo.toml` pinnt seine eigenständige SDK-Abhängigkeit auf denselben Commit. Im Root-Workspace leitet der `[patch]`-Eintrag in `Cargo.toml` diese Git-Abhängigkeit auf `Plugin-Platform/Plugin-SDK/PluginContracts` um; dieses Crate verwendet wiederum die lokalen Pfadabhängigkeiten zu `DatabaseContracts` und `PluginAbi`. Damit besitzt jedes SDK-Crate im Root-Dependency-Graph nur eine Quellidentität.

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
  D --> E[MainConfig laden und AppState konstruieren]
  E --> F[UserApi startApi]
  F --> G[API-/Domain-Bibliotheken aus plugin_root laden]
  G --> H[DataSource-Bibliotheken aus Unterverzeichnissen von plugin_root/database laden]
  H --> I[Genau eine auswählbare DataSource verlangen]
  I --> J[Katalog auflösen; erforderliche API-Endpunkte und Provider-Health prüfen]
  J --> K[Dynamische Rocket-Routen und OpenAPI aufbauen]
  K --> L[API starten]
  L --> M[/healthz Liveness]
  L --> N[/readyz vollständige Readiness plus SELECT 1]
```

API-/Domain-Bibliotheken werden direkt im konfigurierten Plugin-Root gesucht. DataSource-Bibliotheken werden unter jedem direkten Unterverzeichnis von `<plugin_root>/database` gesucht. Beim allgemeinen Plugin-Scan verwendet der API-Start `PluginLoadPolicy::optional_all()` und lädt danach die DataSource-Verzeichnisse separat. Optionale Ladefehler werden protokolliert; die Startfreigabe verlangt dennoch die konfigurierte API-Endpunktmenge, gesunde Endpunkt-Provider und eine eindeutige DataSource-Auswahl.

Der Host-Katalog entsteht aus den Plugin-Manifesten. `PluginRouteFactory` erstellt pro Manifest-Endpunkt eine Rocket-Route und erweitert OpenAPI aus denselben Deskriptoren. Der Plugin-Pfad ist relativ zum konfigurierten `MainConfig.baseUrlExtension`; Plugins dürfen diesen Anwendungsprefix nicht in ihre Manifest-Pfade einbauen.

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

## Plugin-Inventar und aktuelle API-Oberfläche

| Plugin           | Paketversion | Typ          | Manifest-Endpunkte | Aufgabe                                                                                                                       |
| ---------------- | -----------: | ------------ | -----------------: | ----------------------------------------------------------------------------------------------------------------------------- |
| `PatientMaster`  |      `0.5.4` | `Domain`     |                  3 | Patientenliste, Anzahl und Persistierung. Es ist der fachliche Eigentümer der Patientenstammdaten-Use-Cases.                  |
| `ProcessTracker` |      `2.0.4` | `Domain`     |                 14 | Prozessdefinitionen, Patientenprozessinstanzen, Formulare, Views, Dataset-Import/-Export und rekursive Formularpersistierung. |
| `VariantFilter`  |     `0.9.94` | `Domain`     |                  3 | Sessionbezogenes Laden, Caching und Filtern von SNV-Daten.                                                                    |
| `MolgenDB`       |      `2.1.0` | `DataSource` |                  0 | MSSQL-Implementierung des neutralen Datenbankvertrags.                                                                        |

Alle Manifest-Endpunkte werden dynamisch registriert. Die API-Startup-Readiness-Liste in `UserApi/src/ApiHelper/ApiStartUp.rs` enthält 20 Methoden-/Pfadverträge: 3 PatientMaster-Routen, 14 ProcessTracker-Routen und 3 VariantFilter-Routen. Beide Prozessbaum-Routen (`GET /getTreeByProcessId` und `GET /getTreeByProcessValueId`) sind beim Startup erforderlich.

### Beim API-Startup erforderliche Methoden-/Pfadverträge

| Plugin         | Erforderliche Routen                                                                                                                                                                                                                                                                                                                                                                               |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| PatientMaster  | `GET /getTableRowCount`, `GET /getPatientList`, `POST /persistPatient`                                                                                                                                                                                                                                                                                                                             |
| ProcessTracker | `GET /getTreeByProcessId`, `GET /getTreeByProcessValueId`, `GET /getProcessListById`, `GET /getProcessById`, `GET /getFormById`, `GET /getRecursiveFormById`, `GET /getFieldExtension`, `GET /getViewByProcessIdRowCount`, `GET /getViewByProcessId`, `GET /exportDataset`, `POST /importDataset`, `POST /persistProcessTemplate`, `POST /persistProcessForm`, `POST /persistRecursiveProcessForm` |
| VariantFilter  | `GET /getSnvCache`, `POST /filterSnvData`, `POST /loadSnvData`                                                                                                                                                                                                                                                                                                                                     |

Die erforderliche Menge wird über HTTP-Methode und Pfad im Katalog geprüft, nicht über einen fest codierten Plugin-Namen. Zusätzlich wird der Health-Zustand jedes Plugins geprüft, das eine dieser Routen bereitstellt.

## Health, Readiness und Shutdown

- `GET /healthz` ist ein öffentlicher Liveness-Endpunkt und liefert `ok`. Er führt keinen Datenbank-Probeaufruf aus.
- `GET /readyz` prüft das Vorhandensein der erforderlichen Routen, den Health-Zustand ihrer Provider und eine Live-Datenbankprüfung über die ausgewählte DataSource. Der Probeaufruf führt `SELECT 1` aus und erwartet genau eine Zeile. Bei vorübergehender Nichterreichbarkeit der Datenbank liefert der Endpunkt `503`; ein späterer Probeaufruf kann ohne Neustart der API wieder erfolgreich sein.
- Beim Startup werden API-/Plugin-Komposition und DataSource-Kardinalität geprüft. Die tatsächliche SQL-Verbindung wird bewusst erst über `/readyz` geprüft.
- Das API-Lifecycle-Fairing markiert `AppState` beim Rocket-Shutdown als herunterfahrend und versucht, Plugins zu entladen bzw. Worker herunterzufahren. CLI-Operationen führen vor dem Prozessende ihren eigenen expliziten Plugin-Shutdown aus.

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
