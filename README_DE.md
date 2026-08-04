# EZF-Backend

[English version](README_EN.md)

`EZF-Backend` ist ein modularer Rust-Backenddienst für Patienten-, Prozess-, Formular- und View-Daten. Die Anwendung kombiniert eine Rocket-basierte REST API mit einer dynamischen Plugin-Architektur, administrativen Import-/Export-Kommandos und Datenbank-Plugins für Microsoft SQL Server beziehungsweise MySQL.

Diese Dokumentation beschreibt den Stand des zuletzt bereitgestellten Projekts mit Workspace-Version **3.0.7** und Rust-Edition **2024**.

> [!CAUTION]
> **Vor Veröffentlichung oder produktivem Einsatz zuerst die Sicherheitshinweise lesen.** Das bereitgestellte Projektarchiv enthält Konfigurations- und Hilfsdateien, die Zugangsdaten, Tokens oder andere sensible Werte enthalten können. Vorhandene produktive Geheimnisse müssen widerrufen beziehungsweise rotiert und anschließend aus Dateien, Build-Kontext und Git-Historie entfernt werden.

## Inhalt

- [Überblick](#überblick)
- [Architektur](#architektur)
- [Projektstruktur](#projektstruktur)
- [Voraussetzungen](#voraussetzungen)
- [Konfiguration](#konfiguration)
- [Build und Quick Start](#build-und-quick-start)
- [Betrieb und CLI](#betrieb-und-cli)
- [REST API](#rest-api)
- [Authentifizierung mit OIDC](#authentifizierung-mit-oidc)
- [Plugin-System](#plugin-system)
- [Automatisierung und Hilfsskripte](#automatisierung-und-hilfsskripte)
- [Docker](#docker)
- [Tests und Qualitätssicherung](#tests-und-qualitätssicherung)
- [Sicherheit](#sicherheit)
- [Troubleshooting](#troubleshooting)
- [Entwicklungshinweise](#entwicklungshinweise)
- [Lizenz](#lizenz)

## Überblick

### Zentrale Eigenschaften

- Rocket-REST-API mit optionaler OpenAPI-/Swagger-UI
- zwei Build-Modi für die API: `login_required` und `no_login_required`
- OIDC-Authorization-Code-Flow, ausgelegt auf Keycloak-kompatible Provider
- Patienten-, Prozess-, Formular-, rekursive Formular- und View-Abfragen
- Persistenz für Patienten, Prozessformulare, rekursive Formulare und Prozess-Templates
- JSON-Import und -Export über die Kommandozeile
- dynamisch geladene Domain- und Datenbank-Plugins (`.so`, `.dylib`, `.dll`)
- Microsoft-SQL-Server-, MySQL- und ODBC-Komponenten
- konfigurierbare CORS-, Cookie-, Logging- und OIDC-Einstellungen
- getrennte Debug- und Release-Deployment-Verzeichnisse

### Aktueller Checkout

| Eigenschaft                                                 | Wert im bereitgestellten Stand |
| ----------------------------------------------------------- | ------------------------------ |
| Workspace-Version                                           | `3.0.7`                        |
| Rust-Edition                                                | `2024`                         |
| Server-Binary                                               | `BackendSrv`                   |
| HTTP-Framework                                              | Rocket `0.5.1`                 |
| Standardadresse                                             | `0.0.0.0:8081`                 |
| API-Präfix der mitgelieferten Hauptkonfiguration            | `/ezfBackend`                  |
| Login-Modus im Manifest                                     | `login_required`               |
| API-Dokumentation im Manifest                               | `swagger`                      |
| Laufzeitprofil für `Common`                                 | `docker` und `db_mssql`        |
| Primäres Datenbank-Plugin im aktuellen ProcessTracker-Fluss | `MolgenDB`                     |

Die Build-Skripte können Login-, Swagger- und Docker-Feature-Auswahl vor dem Build in den Manifesten verändern. Die Tabelle beschreibt daher den unveränderten Ausgangszustand des hochgeladenen Projekts.

## Architektur

### Komponentenübersicht

```mermaid
flowchart LR
    Browser[Browser oder API-Client]
    Operator[Operator oder CLI]

    subgraph Service[Backend-Prozess]
        BackendSrv["BackendSrv<br/>CLI und Prozessstart"]
        UserApi["UserApi<br/>Rocket REST API"]
        Handlers[REST Handler und Guards]
        UseCases["UseCases<br/>Protokolle und PatientManager"]
        PluginManager["PluginManager<br/>libloading"]
        Infrastructure["Infrastructure<br/>Konfiguration und Datenquellen"]
        Entities["Entities<br/>DTOs und Repositories"]
        Common["Common<br/>Logging, Netzwerk, DB-Helfer"]
    end

    subgraph DomainPlugins[Domain-Plugins]
        ProcessTracker[ProcessTracker]
        Panels[Panels]
    end

    subgraph DatabasePlugins[Datenbank-Plugins]
        MolgenDB["MolgenDB<br/>MS SQL Server"]
        Onkostar["Onkostar<br/>MySQL"]
    end

    MSSQL[(Microsoft SQL Server)]
    MySQL[(MySQL / MariaDB)]

    Browser --> UserApi
    Operator --> BackendSrv
    BackendSrv --> UserApi
    UserApi --> Handlers
    Handlers --> UseCases
    Handlers --> Infrastructure
    UseCases --> PluginManager
    PluginManager --> ProcessTracker
    PluginManager --> Panels
    ProcessTracker --> MolgenDB
    ProcessTracker -. Erweiterung möglich .-> Onkostar
    MolgenDB --> MSSQL
    Onkostar --> MySQL
    Infrastructure --> Entities
    UseCases --> Entities
    UserApi --> Entities
    Infrastructure --> Common
    UseCases --> Common
    UserApi --> Common
```

`ProcessTracker` erzeugt im aktuellen Code seine Datenbankprotokolle für `MolgenDB`. `Onkostar` wird zwar als eigenes Datenbank-Plugin gebaut und bereitgestellt, ist aber ohne Anpassung des Domain-Plugins beziehungsweise der Protokollauswahl nicht der Standardpfad der derzeit gemappten Funktionen.

### Aufgaben der Workspace-Crates

| Crate oder Verzeichnis      | Verantwortung                                                                               |
| --------------------------- | ------------------------------------------------------------------------------------------- |
| `BackendSrv`                | Binärer Einstiegspunkt, CLI-Parsing, Startup, API-Start, Import, Export und Verbindungstest |
| `UserApi`                   | Rocket-Routen, Request Guards, Autorisierung, OIDC, CORS, Fehlerantworten und OpenAPI       |
| `UseCases`                  | Fachprotokolle, `PatientManager`, Plugin-Abstraktionen und dynamischer Plugin-Manager       |
| `Infrastructure`            | Laden der Hauptkonfiguration, Datenquellen und Aufbau konkreter Operationen                 |
| `Entities`                  | Domänenobjekte, DTOs, Repository-Typen, Persistenz- und Fehlerstrukturen                    |
| `Common`                    | Logging, URL-/Netzwerk-Helfer, Auth-Helfer und Datenbankzugriff für MSSQL, MySQL und ODBC   |
| `Plugins/ProcessTracker`    | Fachliche Prozess-, Formular-, Persistenz-, Import- und Exportoperationen                   |
| `Plugins/Panels`            | Zusätzliches Domain-Plugin; im aktuellen `function_modules`-Mapping nicht verwendet         |
| `Plugins/Database/MolgenDB` | Datenbank-Plugin für Microsoft SQL Server; Cache-Unterstützung standardmäßig aktiv          |
| `Plugins/Database/Onkostar` | Datenbank-Plugin für MySQL über unter anderem Diesel/SQLx                                   |
| `welds*`                    | Eingebettete beziehungsweise angepasste ORM- und Connection-Komponenten                     |
| `odbc-rs`                   | Eingebettete ODBC-Bibliothek                                                                |

### Typischer Request-Fluss

```mermaid
sequenceDiagram
    autonumber
    participant C as API-Client
    participant R as Rocket / UserApi
    participant H as Handler / Auth Guards
    participant A as ApiCalls
    participant M as function_modules
    participant PM as PluginManager
    participant PT as ProcessTracker
    participant DBP as MolgenDB-Plugin
    participant DB as MS SQL Server

    C->>R: GET oder POST unter baseUrlExtension
    R->>H: Route, Query und optional Session-Cookie
    H->>H: Query validieren und Benutzer autorisieren
    H->>A: Fachoperation ausführen
    A->>M: Funktion einem Domain-Plugin zuordnen
    M-->>A: ProcessTracker
    A->>PM: Plugin laden oder vorhandene Instanz verwenden
    PM->>PT: buildProtocol und domainSetup
    PT->>DBP: Datenbankprotokoll ausführen
    DBP->>DB: Parametrisierte Abfrage oder Persistenz
    DB-->>DBP: Ergebnis
    DBP-->>PT: Repository
    PT-->>A: OperationResponse
    A-->>H: Domänenobjekt oder ErrorData
    H-->>C: JSON und HTTP-Status
```

Patientenliste und Patientenanzahl werden im aktuellen Code über ein allgemeines Datenbankprotokoll direkt für `MolgenDB` aufgebaut; der dargestellte Domain-Plugin-Schritt gilt vor allem für die gemappten Prozess-, Formular-, View- und Persistenzoperationen.

## Projektstruktur

```text
EZF-Backend/
├── BackendSrv/                         # ausführbarer Dienst und CLI
├── UserApi/                            # Rocket REST API
├── UseCases/                           # Use Cases und Plugin-System
├── Infrastructure/                    # Konfiguration und Datenquellen
├── Entities/                          # Domänenmodelle und Repositories
├── Common/                            # Querschnittsfunktionen
├── Plugins/
│   ├── Panels/                        # Domain-Plugin
│   ├── ProcessTracker/                # Domain-Plugin
│   └── Database/
│       ├── MolgenDB/                  # MS-SQL-Datenbank-Plugin
│       └── Onkostar/                  # MySQL-Datenbank-Plugin
├── welds/                             # ORM-Komponente
├── welds-connections/                 # DB-Verbindungen
├── welds-macros/                      # Proc-Macros
├── odbc-rs/                           # ODBC-Komponente
├── Config/                            # Umgebungsvorlagen
├── deployment/                        # Runtime-Konfiguration und Plugins
├── Docker/                            # Dockerfiles und Image-Skripte
├── Queries/                           # SQL- und Hilfsabfragen
├── TestData/                          # Testdaten
├── docs/                              # weitere Diagramme und Dokumente
├── Cargo.toml                         # Workspace-Manifest
├── Cargo.lock
├── Rocket.toml                        # Rocket-Serverkonfiguration
├── set_enviro.sh                      # verändert Build-Auswahl in Manifesten
├── make.sh                            # Cargo-Build plus Deployment-Staging
├── run_make.sh                        # Release-Build
└── run_make_dev.sh                    # Debug- und Release-Build
```

## Voraussetzungen

### Grundausstattung

- Rust-Toolchain mit Unterstützung für Edition 2024
- Cargo
- C/C++-Build-Werkzeuge und `pkg-config`, abhängig von Plattform und Datenbanktreibern
- auf Linux typischerweise `unixodbc` und `unixodbc-dev`
- für das Onkostar-Plugin gegebenenfalls MySQL-/MariaDB-Client- und Development-Bibliotheken
- erreichbarer Microsoft SQL Server beziehungsweise MySQL/MariaDB für Integrationstests und Betrieb
- ein OIDC-Provider für den Modus `login_required`
- optional Docker, tmux und Caddy

Die Crates `openssl` und `reqwest` sind teilweise mit vendortem TLS konfiguriert. Native Datenbank- und ODBC-Abhängigkeiten können dennoch zusätzliche Systempakete erfordern.

Für `aarch64-apple-darwin` setzt `.cargo/config.toml` aktuell `/opt/homebrew/lib` und `-lodbc` voraus. Zusätzlich liegt im Root eine alternative `config.toml` mit einem direkten Homebrew-unixODBC-Linkerpfad. Diese lokalen Pfade müssen auf anderen macOS-Installationen geprüft beziehungsweise angepasst werden.

### Plattformabhängige Shared Libraries

| Betriebssystem | `EZFBACKEND_SHAREDLIBS` | typische Datei                                                |
| -------------- | ----------------------: | ------------------------------------------------------------- |
| Linux          |                    `so` | `libProcessTracker.so`                                        |
| macOS          |                 `dylib` | `libProcessTracker.dylib`                                     |
| Windows        |                   `dll` | `ProcessTracker.dll` beziehungsweise toolchainabhängiger Name |

Die Staging-Skripte erwarten exakt die in `make.sh` verwendeten Dateinamen. Windows wurde durch die vorhandenen Shell-Skripte nicht als eigener Build-Pfad ausgestaltet.

## Konfiguration

### Erforderliche Umgebungsvariablen

| Variable                    | Zweck                                                                                    | Beispiel                        |
| --------------------------- | ---------------------------------------------------------------------------------------- | ------------------------------- |
| `EZFBACKEND_HOME`           | Absoluter Projekt-/Runtime-Root; für Konfigurations- und Plugin-Pfade praktisch zwingend | `export EZFBACKEND_HOME="$PWD"` |
| `EZFBACKEND_SHAREDLIBS`     | Endung der dynamischen Bibliotheken für das Staging                                      | `so` oder `dylib`               |
| `EZFBACKEND_LOGIN_REQUIRED` | `1` für `login_required`, `0` für `no_login_required`                                    | `1`                             |
| `EZFBACKEND_DOCKERIZED`     | `1` für `docker`, `0` für `without_docker`                                               | `0`                             |
| `EZFBACKEND_SWAGGERUI`      | `1` für `swagger`, `0` für `noswagger`                                                   | `1`                             |

`getHomeDir()` fällt bei fehlendem `EZFBACKEND_HOME` auf eine leere Zeichenfolge zurück. Dadurch entstehen relative oder falsche Pfade. Die Variable sollte deshalb bei Build **und** Laufzeit explizit gesetzt sein.

### Laufzeitpfade

```text
$EZFBACKEND_HOME/
└── deployment/
    ├── config.json
    ├── debug/
    │   └── plugins/
    │       ├── libProcessTracker.<ext>
    │       ├── libPanels.<ext>
    │       └── database/
    │           ├── MolgenDB/
    │           │   ├── libMolgenDB.<ext>
    │           │   ├── config.json
    │           │   └── database.ini
    │           └── Onkostar/
    │               ├── libOnkostar.<ext>
    │               ├── config.json
    │               └── database.ini
    └── release/
        └── plugins/                   # gleiche Struktur für Release
```

Ein Debug-Binary lädt aus `deployment/debug/plugins`; ein Release-Binary aus `deployment/release/plugins`. Die Hauptkonfiguration wird immer aus `deployment/config.json` gelesen.

### Hauptkonfiguration

Vor dem Build wird eine passende Vorlage nach `Config/config.json` kopiert. `make.sh` kopiert diese Datei anschließend nach `deployment/config.json`.

Verfügbare Vorlagen im Projekt umfassen unter anderem:

```text
Config/config.json
Config/config_dev.json
Config/config_local.json
Config/config_local_test.json
Config/config_prod.json
Config/config_test.json
```

Wichtige Felder des tatsächlichen `MainConfig`-Schemas:

| Feld                          | Bedeutung                                                                             |
| ----------------------------- | ------------------------------------------------------------------------------------- |
| `function_modules`            | Zuordnung fachlicher Funktionsnamen zu Domain-Plugins                                 |
| `allowedOrigins`              | Whitelist für CORS-Origins                                                            |
| `servicelocation`             | Pfad relativ zu `EZFBACKEND_HOME`, in dem `/version` das Binary `BackendSrv` ausführt |
| `deploymentlocation`          | Deployment-Verzeichnis für Auth-/Runtime-Daten                                        |
| `loglevel`                    | Logging-Level                                                                         |
| `domain`                      | optionale Cookie-Domain                                                               |
| `secureCookie`                | `Secure`-Attribut des Session-Cookies                                                 |
| `httpOnlyCookie`              | `HttpOnly`-Attribut des Session-Cookies                                               |
| `cookieExpireSeconds`         | Gültigkeitsdauer des Cookies                                                          |
| `baseUrlExtension`            | Präfix der Daten-API, beispielsweise `/ezfBackend`                                    |
| `oiidentitysource`            | konfigurierte Identitätsquelle                                                        |
| `oisidkey`                    | Claim-/SID-Schlüssel                                                                  |
| `oisecretkeys`                | Liste relevanter Secret-Claims oder Schlüssel                                         |
| `oiuserkeys`                  | Zuordnung der Benutzer-Claims                                                         |
| `oiusergroupkeys`             | Zuordnung der Gruppen-Claims                                                          |
| `oildapconfigurationendpoint` | LDAP-/Identity-Konfigurationsendpunkt                                                 |
| `oikeycloakbase`              | Basis-URL des OIDC-/Keycloak-Providers                                                |
| `oirealm`                     | Realm                                                                                 |
| `oiclientid`                  | OIDC Client ID                                                                        |
| `oiclientsecret`              | OIDC Client Secret                                                                    |
| `oiredirectendpoint`          | Callback-URL für `/redirect`                                                          |
| `oilogoutendpoint`            | Logout-Endpunkt                                                                       |
| `oiauthendpoint`              | Authorization-Endpunkt                                                                |
| `oikeycloaktokenendpoint`     | Token-Endpunkt des OIDC-Providers                                                     |
| `oildaptokenendpoint`         | Token-Endpunkt der zusätzlichen Identitätsquelle                                      |
| `loginurl`                    | vom Frontend verwendete Login-URL                                                     |
| `redirectafterlogin`          | Ziel nach Login beziehungsweise Logout                                                |
| `systemuser`                  | technischer Benutzer im Modus `no_login_required`                                     |

Sicherer, unvollständiger Konfigurationsausschnitt:

```json
{
  "allowedOrigins": ["https://frontend.example.org"],
  "servicelocation": "/target/release/",
  "deploymentlocation": "deployment",
  "loglevel": "info",
  "domain": "example.org",
  "secureCookie": true,
  "httpOnlyCookie": true,
  "cookieExpireSeconds": 28800,
  "baseUrlExtension": "/ezfBackend",
  "oikeycloakbase": "https://identity.example.org",
  "oirealm": "example-realm",
  "oiclientid": "ezf-backend",
  "oiclientsecret": "<aus Secret Store injizieren>",
  "oiredirectendpoint": "https://api.example.org/redirect",
  "redirectafterlogin": "https://frontend.example.org/login-callback",
  "systemuser": "development-system-user"
}
```

Der Ausschnitt ist **nicht vollständig** und kann nicht unverändert als `MainConfig` verwendet werden. Als Basis sollte eine vorhandene Vorlage verwendet und mit sicheren Werten befüllt werden.

### Aktuelles Funktions-Mapping

Die mitgelieferte Hauptkonfiguration ordnet derzeit folgende Operationen `ProcessTracker` zu:

```text
GetTemplateProcessList
GetFormListByProcessId
GetFormFieldsByFormId
GetRecursiveFormFieldsByFormId
GetFieldExtension
GetProcessListByPatientId
GetViewByProcessIdRowCount
GetViewByProcessId
PersistProcessForm
PersistRecursiveProcessForm
DatasetExporter
DatasetImporter
ProcessTemplateImporter
PersistAllPatientsForAnalysis
```

Die Schlüssel müssen exakt zu den in `UseCases::Protocol` beziehungsweise `ProcessTracker` erwarteten Namen passen.

### Datenbankkonfiguration

Jedes Datenbank-Plugin besitzt eine `config.json` und eine pipe-separierte `database.ini`. `make.sh` kopiert beide Dateien in das jeweilige Profilverzeichnis. Typische Schlüssel in `database.ini` sind Benutzername, Passwort, Server und Datenbankname.

> [!WARNING]
> Diese Dateien dürfen keine produktiven Zugangsdaten im Repository, in Artefakten oder im Docker-Build-Kontext enthalten. Für den Betrieb sollten sie erst zur Laufzeit über ein Secret-Volume oder einen vergleichbaren Mechanismus bereitgestellt werden.

### Rocket-Konfiguration

`Rocket.toml` definiert im bereitgestellten Stand unter anderem:

```toml
[global]
address = "0.0.0.0"
port = 8081
workers = 16
max_blocking = 512
keep_alive = 5

[default.limits]
string = "5 MiB"
```

Die Datei enthält außerdem einen statischen `secret_key`. Dieser Wert darf nicht für produktive Umgebungen übernommen werden. Ein eindeutiger, sicher verwalteter Schlüssel muss pro Umgebung injiziert werden.

## Build und Quick Start

### Empfohlener lokaler Development-Build

1. Repository-Root öffnen und Runtime-Variablen setzen:

   ```bash
   cd EZF-Backend
   export EZFBACKEND_HOME="$PWD"

   case "$(uname -s)" in
     Darwin) export EZFBACKEND_SHAREDLIBS=dylib ;;
     Linux)  export EZFBACKEND_SHAREDLIBS=so ;;
     *)      echo "Shared-Library-Endung manuell setzen"; exit 1 ;;
   esac

   export EZFBACKEND_LOGIN_REQUIRED=0
   export EZFBACKEND_DOCKERIZED=0
   export EZFBACKEND_SWAGGERUI=1
   ```

2. Eine Konfiguration auswählen, **alle Geheimnisse ersetzen** und als Build-Eingabe ablegen:

   ```bash
   cp Config/config_local.json Config/config.json
   $EDITOR Config/config.json
   $EDITOR Plugins/Database/MolgenDB/config.json
   $EDITOR Plugins/Database/MolgenDB/database.ini
   ```

3. Skripte ausführbar machen und Debug plus Release bauen:

   ```bash
   chmod +x set_enviro.sh make.sh run_make.sh run_make_dev.sh
   ./run_make_dev.sh
   ```

4. Release-Server starten:

   ```bash
   export EZFBACKEND_HOME="$PWD"
   ./target/release/BackendSrv
   ```

5. Basisprüfung:

   ```bash
   curl --fail http://localhost:8081/ezfBackend/version
   ```

Der `/version`-Endpunkt startet intern das Binary aus `EZFBACKEND_HOME + servicelocation + BackendSrv` mit `-V`. `servicelocation` muss deshalb zum tatsächlichen Ablageort passen.

### Release-Build

```bash
export EZFBACKEND_HOME="$PWD"
export EZFBACKEND_SHAREDLIBS=so
export EZFBACKEND_LOGIN_REQUIRED=1
export EZFBACKEND_DOCKERIZED=1
export EZFBACKEND_SWAGGERUI=0

cp Config/config_prod.json Config/config.json
# Secrets und URLs sicher ersetzen.
./run_make.sh
```

`run_make.sh` baut nur Release und entfernt anschließend große Teile der Cargo-Zwischenartefakte. `run_make_dev.sh` baut Debug **und** Release.

### Was die Build-Skripte tun

```mermaid
flowchart TD
    Env[EZFBACKEND_* Umgebungsvariablen]
    Run[run_make.sh oder run_make_dev.sh]
    Set[set_enviro.sh]
    Manifests["Cargo.toml-Dateien<br/>werden verändert"]
    Cargo["cargo build --workspace<br/>Debug und/oder Release"]
    Target["target/{profile}<br/>Binary und cdylib-Dateien"]
    Stage[make.sh Staging]
    Deployment["deployment/{profile}/plugins<br/>plus deployment/config.json"]
    Runtime[BackendSrv zur Laufzeit]

    Env --> Run
    Run --> Set
    Set --> Manifests
    Manifests --> Cargo
    Cargo --> Target
    Target --> Stage
    Stage --> Deployment
    Deployment --> Runtime
```

`set_enviro.sh` arbeitet nicht nur mit temporären Cargo-Flags, sondern verändert `Cargo.toml`-Dateien per `sed` und erzeugt `.bak`-Dateien. Es passt insbesondere an:

- die Workspace-/Crate-Version,
- das Default-Feature von `UserApi` (`login_required` oder `no_login_required`),
- das Swagger-Feature in der `BackendSrv`-Abhängigkeit,
- das erste `Common`-Feature auf `docker` oder `without_docker`.

Änderungen an Manifesten sollten nach einem Build geprüft und gegebenenfalls über die Versionskontrolle zurückgesetzt werden.

### Cargo-Build ohne Staging

```bash
cargo build -p BackendSrv
cargo build -p BackendSrv --release
```

Diese Befehle kompilieren das Binary und seine Rust-Abhängigkeiten, bauen beziehungsweise platzieren aber nicht automatisch alle `cdylib`-Plugins in der erforderlichen Deployment-Struktur. Für einen lauffähigen Gesamtstand sind die Projektskripte oder ein äquivalenter manueller Staging-Schritt erforderlich.

> [!IMPORTANT]
> `BackendSrv` besitzt selbst **keine** Cargo-Features namens `swagger`, `login_required`, `docker` oder `db_mssql`. Befehle wie `cargo build -p BackendSrv --features swagger,...` sind für den aktuellen Manifestaufbau nicht gültig. Die Auswahl erfolgt über Features der abhängigen Crates und im bereitgestellten Workflow über `set_enviro.sh`.

### Datenbank-Feature-Auswahl

`Common` definiert `db_mssql`, `db_mysql` und `db_odbc`. Im aktuellen Stand sind Datenbankfeatures in mehreren Abhängigkeitsdeklarationen fest eingetragen; die Umgebungs-Buildskripte schalten das Datenbankfeature nicht zentral um. Eine andere Kombination erfordert daher eine konsistente Anpassung der betroffenen `Cargo.toml`-Dateien und Tests aller Plugin-Abhängigkeiten.

## Betrieb und CLI

Ohne administrative Argumente startet `BackendSrv` die API. Sobald ein Import-, Export-, Systemuser- oder Verbindungstest-Argument gesetzt ist, wird nur die betreffende CLI-Funktion ausgeführt.

### Hilfe und Version

```bash
./target/release/BackendSrv --help
./target/release/BackendSrv --version
```

### Systembenutzer anlegen oder aktualisieren

```bash
./target/release/BackendSrv --sysuser
# Kurzform
./target/release/BackendSrv -u
```

### Datenbankverbindung testen

```bash
./target/release/BackendSrv --connect
# Kurzform
./target/release/BackendSrv -c
```

Der aktuelle Verbindungstest prüft die Konfiguration des `MolgenDB`-Plugins.

### JSON importieren

Einzelne oder kommaseparierte Dateien:

```bash
./target/release/BackendSrv \
  --import './data/a.json,./data/b.json'
```

Alle JSON-Dateien eines Verzeichnisses:

```bash
./target/release/BackendSrv \
  --dir \
  --import ./data/import
```

Prozess-Templates statt Prozessdaten importieren:

```bash
./target/release/BackendSrv \
  --template \
  --import ./data/template.json
```

### JSON exportieren

```bash
./target/release/BackendSrv --export ./data/export
./target/release/BackendSrv --template --export ./data/template-export
```

### Exit-Codes

| Code | Bedeutung                                                            |
| ---: | -------------------------------------------------------------------- |
|  `0` | Erfolg                                                               |
|  `1` | Systemuser konnte nicht ermittelt, erstellt oder aktualisiert werden |
|  `2` | Import fehlgeschlagen                                                |
|  `3` | Export fehlgeschlagen                                                |
|  `4` | Datenbankverbindungstest fehlgeschlagen                              |
|  `5` | Startup-/Konfigurationsvorbereitung fehlgeschlagen                   |
|  `6` | API konnte nicht gestartet werden oder API-Thread ist abgestürzt     |

### Launcher-Skripte

- `BACKEND_LAUNCHER` startet den Dienst über `cargo run --release -q` und verwaltet eine PID-Datei.
- `DBACKEND_LAUNCHER` erwartet ein bereits bereitgestelltes Binary im durch das Skript definierten Basisverzeichnis.
- `TERMINAL` und `DTERMINAL` verwalten tmux-Sessions für die jeweiligen Launcher.

Die Pfade in diesen Skripten sollten vor Einsatz auf die Zielumgebung geprüft werden. Zum Beenden wird teilweise `kill -9` verwendet; für Produktion ist ein kontrolliertes Signal- und Prozessmanagement vorzuziehen.

## REST API

### Basis-URLs

Mit der mitgelieferten Hauptkonfiguration:

```bash
ORIGIN='http://localhost:8081'
BASE_URL="$ORIGIN/ezfBackend"
```

Fast alle fachlichen Endpunkte werden unter `baseUrlExtension` eingebunden. Im Login-Modus liegen die OIDC-Browserrouten `/login`, `/redirect`, `/logout` und `/isAuthenticated` dagegen am Server-Root.

### Wichtige Besonderheit: verschachtelter `query`-Parameter

Viele Endpunkte erwarten **einen einzigen äußeren Parameter** namens `query`. Dessen Wert ist selbst eine Query-Zeichenfolge:

```text
?query=template=true&includeinactives=false
```

Robust mit `curl`:

```bash
curl --get "$BASE_URL/getProcessListById" \
  --data-urlencode 'query=template=true&includeinactives=false'
```

Bei Browser-, SDK- oder Proxy-Clients muss der innere Wert korrekt URL-kodiert werden, damit `&includeinactives=false` nicht als zweiter äußerer Parameter interpretiert wird.

### Allgemeine und Auth-Endpunkte

| Methode | Pfad                           | Modus     | Beschreibung                                                      |
| ------- | ------------------------------ | --------- | ----------------------------------------------------------------- |
| `GET`   | `${BASE_URL}/version`          | beide     | führt `BackendSrv -V` aus und liefert dessen Ausgabe              |
| `GET`   | `${BASE_URL}/getLoginUrl`      | beide     | Login-URL; im No-Login-Modus Redirect zum konfigurierten Frontend |
| `GET`   | `/login`                       | nur Login | startet den OIDC-Authorization-Code-Flow                          |
| `GET`   | `/redirect?code=...&state=...` | nur Login | OIDC-Callback und Token-Austausch                                 |
| `GET`   | `/isAuthenticated`             | nur Login | prüft das Session-Cookie                                          |
| `GET`   | `${BASE_URL}/getLogoutUrl`     | nur Login | liefert die konfigurierte Provider-Logout-URL                     |
| `GET`   | `${BASE_URL}/getlogout`        | nur Login | entfernt die serverseitige Session beziehungsweise das Cookie     |
| `GET`   | `/logout`                      | nur Login | Redirect zum konfigurierten Ziel nach Logout                      |

### Lese-Endpunkte

| Methode | Pfad                          | Inhalt des inneren `query`-Werts                                                               |
| ------- | ----------------------------- | ---------------------------------------------------------------------------------------------- |
| `GET`   | `/getTableRowCount`           | `table=patients[&filter=<Base64-JSON>]`                                                        |
| `GET`   | `/getPatientList`             | `table=patients[&filter=<Base64-JSON>]`                                                        |
| `GET`   | `/getProcessListById`         | Templates: `template=true[&includeinactives=false]`; Patient: `template=false&pid=<patientId>` |
| `GET`   | `/getProcessById`             | `template=<bool>&pid=<processId-oder-processValueId>[&includeinactives=false]`                 |
| `GET`   | `/getFormById`                | `template=<bool>&pid=<processId-oder-processValueId>&fid=<formId>[&includeinactives=false]`    |
| `GET`   | `/getRecursiveFormById`       | `pid=<processValueId>&fid=<formId>&pfvid=<parentFormValueId>[&cfvid=<childFormValueId>]`       |
| `GET`   | `/getFieldExtension`          | `formid=<formId>&fieldid=<fieldId>&optionnames=<Namen>[&formvalueid=<formValueId>]`            |
| `GET`   | `/getViewByProcessIdRowCount` | `table=patients&pid=<processId>[&filter=<Base64-JSON>]`                                        |
| `GET`   | `/getViewByProcessId`         | `table=patients&pid=<processId>[&filter=<Base64-JSON>]`                                        |

Alle Pfade der Tabelle werden an `${BASE_URL}` angehängt. Für tabellenbasierte Operationen akzeptiert die aktuelle Validierung ausschließlich `patients`.

Die Quellcode-Kommentare an `getFieldExtension` nennen zusätzlich ältere Parameter wie `value` und `processValueId`. Der aktive Handler liest dagegen `formid`, `fieldid`, `optionnames` und optional `formvalueid`; diese Tabelle folgt der ausführbaren Implementierung.

### Beispielaufrufe

```bash
curl --get "$BASE_URL/getPatientList" \
  --data-urlencode 'query=table=patients'
```

```bash
curl --get "$BASE_URL/getProcessListById" \
  --data-urlencode 'query=template=false&pid=PATIENT_ID'
```

```bash
curl --get "$BASE_URL/getFormById" \
  --data-urlencode 'query=template=false&pid=PROCESS_VALUE_ID&fid=FORM_ID'
```

```bash
curl --get "$BASE_URL/getRecursiveFormById" \
  --data-urlencode 'query=pid=PROCESS_VALUE_ID&fid=FORM_ID&pfvid=PARENT_FORM_VALUE_ID'
```

```bash
curl --get "$BASE_URL/getFieldExtension" \
  --data-urlencode 'query=formid=FORM_ID&fieldid=FIELD_ID&optionnames=OPTION_A,OPTION_B'
```

Im Modus `login_required` müssen Aufrufe das vom Browser-Login erzeugte Session-Cookie mitsenden.

### Session-bezogener SNV-Load

`POST ${BASE_URL}/loadSnvData` lädt SNVs für einen oder mehrere Patienten in
den Cache der aktuellen Session:

```json
{
  "patient_ids": [
    "11111111-1111-1111-1111-111111111111",
    "22222222-2222-2222-2222-222222222222"
  ]
}
```

Die erste Version akzeptiert ausschließlich eindeutige Patienten-IDs. Solange
die UI noch keine Analyseauswahl unterstützt, verwendet das Backend pro
Patient die erste Analyse in stabiler ID-Reihenfolge und liefert eine
`TEMPORARY_ANALYSIS_AUTO_SELECTION`-Warnung mit der ausgewählten Analyse-ID.
Das ist ein technischer Workaround und keine klinische Rangfolge.

Fehlt bei mindestens einem angefragten Patienten eine Analyse, antwortet der
Endpunkt mit `200 OK`, `status: "not_loaded"` und einer beschreibenden
`NO_ANALYSIS_FOUND`-Warnung. Aus diesem Request wird nichts veröffentlicht;
der vorherige Session-Cache bleibt unverändert. Der
[SNV-Load-API-Leitfaden](docs/guides/snv-load-api.md) beschreibt den
vollständigen Antwortvertrag, Generationen, Cache-Lebensdauer und Reset.

### Persistenz-Endpunkte

| Methode | Pfad                           | JSON-Body                                                               |
| ------- | ------------------------------ | ----------------------------------------------------------------------- |
| `POST`  | `/persistLogFromUi`            | `LogFromUx` mit `logObject`, `logLevel`, `element`, `action`, `message` |
| `POST`  | `/persistProcessTemplate`      | beliebiges JSON, das dem erwarteten Prozess-Template-Schema entspricht  |
| `POST`  | `/persistProcessForm`          | `WrapupProcess`                                                         |
| `POST`  | `/persistRecursiveProcessForm` | `WrapupRecursiveProcess`                                                |
| `POST`  | `/persistPatient`              | `WrapupPatient`                                                         |

Alle Pfade werden an `${BASE_URL}` angehängt.

Minimaler Wrapper für ein Prozessformular:

```json
{
  "is_new": false,
  "process_value_id": "PROCESS_VALUE_ID",
  "patient_id": "PATIENT_ID",
  "process_id": "PROCESS_ID",
  "process_form": {
    "...": "vollständiges Entities::Data::FormCore::Form-Objekt"
  }
}
```

Patienten-Wrapper:

```json
{
  "is_new": true,
  "patient_core": {
    "...": "vollständiges Entities::Data::PatientCore::PatientCore-Objekt"
  }
}
```

Beispiel für einen Template-Upload:

```bash
curl --request POST "$BASE_URL/persistProcessTemplate" \
  --header 'Content-Type: application/json' \
  --data-binary @process-template.json
```

### Test-/Swagger-Redirect-Routen

Für die Leseoperationen existieren zusätzliche Routen mit dem Suffix `Test`, beispielsweise `getProcessByIdTest`. Sie nehmen `testparams` entgegen und leiten auf den eigentlichen Endpunkt um. Diese Routen dienen vor allem der Eingabe komplexer Query-Strings in der Swagger-UI und sollten nicht als separate fachliche API betrachtet werden.

### Swagger und OpenAPI

Bei aktivem Feature `swagger` ist die UI unter dem API-Präfix vorgesehen:

```text
http://localhost:8081/ezfBackend/docs
```

Das OpenAPI-Dokument wird relativ dazu als `../openapi.json` referenziert, typischerweise also:

```text
http://localhost:8081/ezfBackend/openapi.json
```

Der exakte Mount folgt `baseUrlExtension`. Startlogs und registrierte Rocket-Routen sind im Zweifel maßgeblich.

## Authentifizierung mit OIDC

### Login-Sequenz

```mermaid
sequenceDiagram
    autonumber
    participant B as Browser
    participant API as EZF-Backend
    participant IdP as OIDC / Keycloak
    participant Token as Token-Endpunkt

    B->>API: GET /login
    API-->>B: 303 Redirect zum Authorization-Endpunkt
    B->>IdP: Login und Zustimmung
    IdP-->>B: Redirect /redirect?code=...&state=authentication
    B->>API: GET /redirect
    API->>Token: Authorization Code gegen Tokens tauschen
    Token-->>API: Access-, ID- und optional Refresh-Token
    API->>API: Claims auswerten, Benutzer/Gruppen auflösen
    API-->>B: Session-Cookie mit Secure/HttpOnly gemäß Config
    API-->>B: Redirect zu redirectafterlogin
    B->>API: Fachrequest mit Session-Cookie
    API-->>B: autorisierte JSON-Antwort
```

Das erzeugte Session-Cookie verwendet im aktuellen Code `SameSite=Lax`; Domain, `Secure`, `HttpOnly` und Ablauf werden aus der Hauptkonfiguration übernommen.

Im Modus `no_login_required` wird statt eines authentifizierten Benutzers der konfigurierte `systemuser` verwendet. Dieser Modus ist nur für kontrollierte Entwicklung beziehungsweise Tests geeignet und darf nicht unbeabsichtigt produktiv betrieben werden.

Die Autorisierung prüft neben der Authentifizierung auch angeforderte Ressourcen und Prozessbezug. Claim-Namen und Gruppenzuordnungen werden über die `oi*`-Felder konfiguriert.

## Plugin-System

### Plugin-Vertrag

Domain- und Datenbank-Plugins werden als `cdylib` gebaut. Jede Bibliothek muss das Symbol `Instantiate` exportieren und ein Objekt liefern, das `IPlugin` implementiert. Der Lebenszyklus umfasst:

1. Bibliothek anhand der plattformspezifischen Endung finden.
2. `Instantiate` über `libloading` auflösen.
3. `on_load()` ausführen.
4. `buildProtocol()` und `domainSetup()` für die gewünschte Operation aufrufen.
5. Operation über die Plugin-Domain ausführen.
6. Beim Entladen `on_unload()` aufrufen.

Der Plugin-Manager verhindert doppelte Ladevorgänge anhand kanonischer Dateipfade und vergibt interne IDs ab `0x00ff_ffff`.

### Verfügbare Plugins

| Plugin           | Typ       | Aktuelle Rolle                                                                                           |
| ---------------- | --------- | -------------------------------------------------------------------------------------------------------- |
| `ProcessTracker` | Domain    | Implementiert die derzeit gemappten Prozess-, Formular-, View-, Import-/Export- und Persistenzfunktionen |
| `Panels`         | Domain    | Wird gebaut und gestaged, ist in der aktuellen Hauptkonfiguration aber keiner Funktion zugeordnet        |
| `VariantFilter`  | Domain    | Verwaltet validierte SNV-Datensätze und den atomaren Session-bezogenen In-Memory-Load-Cache               |
| `MolgenDB`       | Datenbank | MS-SQL-Zugriff; von den aktuellen ProcessTracker-Protokollen verwendet                                   |
| `Onkostar`       | Datenbank | MySQL-Zugriff; als Plugin vorhanden, jedoch nicht Standardziel der aktuellen ProcessTracker-Protokolle   |

### Neues Domain-Plugin ergänzen

1. Neues Workspace-Crate mit `[lib] crate-type = ["cdylib"]` anlegen.
2. `IPlugin` und die benötigte `IDomain`-Logik implementieren.
3. Konstruktor mit dem bereitgestellten `declare_plugin!`-Makro exportieren.
4. Das Crate in die Workspace-Mitglieder aufnehmen.
5. `make.sh` oder einen eigenen Staging-Prozess um die neue Bibliothek erweitern.
6. Funktionsnamen in `function_modules` auf den exakten Plugin-Namen abbilden.
7. Debug- und Release-Ladevorgang sowie `on_unload()` testen.

Weil Rust-Trait-Objekte über eine dynamische Bibliotheksgrenze ausgetauscht werden, müssen Host und Plugin mit kompatibler Toolchain, Dependency-Auflösung und ABI-Annahme gebaut werden. Ein gemeinsamer Workspace-Build ist daher der vorgesehene Weg.

`make.sh` baut `VariantFilter` mit dem Feature `dynamic_plugin` und legt
`libVariantFilter` bei Debug- und Release-Deployments neben den anderen
Domain-Plugins ab.

## Automatisierung und Hilfsskripte

### Testdaten laden

`00-load_data.sh` unterstützt zwei Betriebsarten:

```bash
# Vom Host: führt den Befehl im fest benannten Development-Container aus.
./00-load_data.sh

# Innerhalb des Containers: legt/aktualisiert den Systemuser und importiert docs/TestCases.
./00-load_data.sh -c
```

Ohne `-c` verwendet das Skript derzeit den festen Containernamen `ezf-dev-backend-1`. Mit `-c` wird intern sinngemäß `cargo run --release -q -- -u -d -i docs/TestCases` ausgeführt. Containernamen und Datenpfad sollten für die jeweilige Umgebung parametrisiert werden.

### Release-/Deployment-Helfer

`01-deploy.sh` automatisiert Git- und Release-Schritte:

```text
-b <branch>                  optionalen Branch vor dem Build mergen
-v major|minor|patch|deploy  Pflichtangabe für Versionsmodus
-m <message>                 eigene Commit-Nachricht
-c                           anschließend Docker-Image bauen/pushen
```

Der aktive Ablauf führt `git pull`, optional `git merge`, eine Versionsänderung in `run_make.sh`/`run_make_dev.sh`, den Release-Build, `git commit` und `git push` aus. Das Skript verändert und publiziert damit den aktuellen Branch. Es sollte nur auf einem sauberen Arbeitsbaum, mit geschützten Branch-Regeln und nach manueller Prüfung eingesetzt werden. Die Option `-c` wählt das Docker-Ziel anhand des Branchnamens.

### GitHub Actions

Unter `.github/workflows/` liegen zwei manuell auslösbare Workflows:

- `Build_dev.yml` baut und pusht das Development-Image für `linux/amd64` und `linux/arm64`; Tags sind `latest` und der Commit-SHA.
- `Build_prod.yml` baut und pusht das Production-Image mit dem Tag `latest`; ohne explizite Plattformangabe wird die Plattform des GitHub-Runners verwendet.

Beide Workflows authentifizieren sich über das von GitHub bereitgestellte `GITHUB_TOKEN`. Für reproduzierbare Releases sollten zusätzlich unveränderliche Versions-/Digest-Tags, Provenance/SBOM und eine Freigabestufe vorgesehen werden.

### Reverse Proxy

Der mitgelieferte `Caddyfile`-Matcher proxyt aktuell nur `POST /redirect` an Port 8081. Die Rocket-Route für den OIDC-Callback ist dagegen als `GET /redirect` implementiert. Vor Verwendung muss diese Methodenabweichung korrigiert und das vollständige öffentliche Routing einschließlich TLS und Forwarded-Headern definiert werden.

## Docker

### Vorhandene Dockerfiles

| Datei                    | Login | Swagger | Konfigurationsvorlage                   |
| ------------------------ | ----: | ------: | --------------------------------------- |
| `Docker/dockerfile_dev`  |   aus |      an | `Config/config_dev.json`                |
| `Docker/dockerfile_test` |    an |      an | aktuell `Config/config_local_test.json` |
| `Docker/dockerfile_prod` |    an |     aus | `Config/config_prod.json`               |

Alle Images installieren unter anderem `unixodbc`, bauen mit `run_make.sh` und räumen anschließend über `Docker/Clean_container.sh` auf. Das Cleanup-Skript reduziert `/opt/ezf-backend` auf das Binary `BackendSrv`, `deployment`, `Rocket.toml`, `Cargo.toml`, die Launcher und `docs/TestCases`.

Die Dockerfiles führen vor dem Build `cargo update` aus. Dadurch kann trotz vorhandenem `Cargo.lock` eine andere Dependency-Auflösung entstehen. Für reproduzierbare Images sollte dieser Schritt entfernt und stattdessen mit dem geprüften Lockfile sowie `--locked` gebaut werden.

> [!IMPORTANT]
> Das Standardkommando aller drei Dockerfiles ist `tail -f /dev/null`. Der Backenddienst startet beim Containerstart daher **nicht automatisch**. Der Prozess muss über einen überschriebenen `command`/`entrypoint`, `DTERMINAL`, `DBACKEND_LAUNCHER` oder direkt über das bereitgestellte Binary gestartet werden.

Beispiel für einen lokalen Build:

```bash
docker build \
  --platform linux/amd64 \
  --file Docker/dockerfile_dev \
  --tag ezf-backend_dev:local \
  .
```

Beispiel für einen direkten Start mit dem durch `Clean_container.sh` erzeugten Layout:

```bash
docker run --rm \
  --publish 8081:8081 \
  --mount type=bind,src="$PWD/runtime-secrets",dst=/run/secrets,readonly \
  ezf-backend_dev:local \
  /opt/ezf-backend/BackendSrv
```

Vor Verwendung müssen Pfade, Konfiguration und Secret-Mounts an das tatsächliche Image-Layout angepasst werden.

### Image-Build und GHCR

`Docker/Create_docker_image.sh` unterstützt:

```text
-e dev|test|prod   Umgebung wählen, Standard: dev
-b                 vorhandenes lokales Image verwenden, nicht neu bauen
-n                 kein latest-Tag setzen
-u <username>      GitHub-Benutzername
-t <token>         GitHub-Token
```

Beispiel:

```bash
bash Docker/Create_docker_image.sh \
  -e dev \
  -u "$GITHUB_USER" \
  -t "$GITHUB_TOKEN"
```

Das Skript baut standardmäßig für `linux/amd64`, taggt mit der Workspace-Version und pusht nach GHCR. Tokens sollten ausschließlich über den CI-Secret-Store oder `--password-stdin` bereitgestellt und niemals in `Docker/ghcr.login` persistiert werden.

## Tests und Qualitätssicherung

### Empfohlene Prüfungen

```bash
cargo fmt --all --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Zusätzlich, sofern installiert:

```bash
cargo audit
cargo deny check
```

Ein Teil der Tests in `Infrastructure`, `UserApi`, `welds*` und `odbc-rs` ist lokal ausführbar. Datenbank-, Plugin- und Authentifizierungsflüsse benötigen jedoch eine passende Runtime-Konfiguration, gestagte Shared Libraries, erreichbare externe Systeme und gegebenenfalls Testdaten.

### Sinnvolle Integrationsprüfungen

- Start mit Debug- und Release-Binary; beide Plugin-Verzeichnisse prüfen.
- `BackendSrv --connect` gegen eine isolierte Testdatenbank.
- `/version`, Patientenliste und mindestens eine ProcessTracker-Operation.
- OIDC-Login, ungültiger `state`, abgelaufene Session und Logout.
- CORS mit erlaubter und nicht erlaubter Origin.
- Import/Export mit gültigen, ungültigen und teilweise fehlerhaften Dateien.
- Plugin fehlt, falsche Dateiendung, fehlendes `Instantiate` und fehlschlagendes `on_load()`.
- Buildvarianten Login/No-Login und Swagger/No-Swagger.

## Sicherheit

### Sofortmaßnahmen für das bereitgestellte Archiv

Das Projekt enthält beziehungsweise referenziert mehrere Dateien, die als geheimnisbehaftet behandelt werden müssen:

```text
Rocket.toml
permission.sh
Config/*.json
Plugins/Database/*/config.json
Plugins/Database/*/database.ini
Docker/ghcr.login
docs/export_prod/
docs/keycloak/realm.json
.git/
log/
deployment/
```

Vor Weitergabe oder Deployment:

1. Alle möglicherweise echten OIDC-, Datenbank-, API- und Registry-Zugangsdaten widerrufen oder rotieren.
2. Geheimnisse aus dem aktuellen Dateibaum **und aus der Git-Historie** entfernen.
3. Bereinigte Konfigurationsvorlagen mit Platzhaltern committen.
4. Produktive Werte nur über Secret Store, Kubernetes Secret, Docker Secret, CI-Variable oder restriktiv gemountete Runtime-Datei bereitstellen.
5. Erzeugte Logs, Deployment-Binaries, Datenbankdateien, Exportdaten unter `docs/export_prod`, Realm-Exporte und das eingebettete `.git` nicht in Release-Archive übernehmen. Test- und Exportdaten vor Verwendung auf Personenbezug prüfen und konsequent anonymisieren.

### Weitere Härtung

- `secureCookie=true` und `httpOnlyCookie=true` in HTTPS-Umgebungen beibehalten.
- Ein angemessenes `SameSite`-Verhalten prüfen und explizit konfigurieren.
- `allowedOrigins` in Produktion auf konkrete HTTPS-Origins begrenzen.
- Eigenen Rocket-`secret_key` pro Umgebung verwenden.
- OIDC-Signatur, Issuer, Audience, Ablauf und Not-Before vollständig validieren.
- **Bekannter sicherheitskritischer Befund:** Der aktuelle Keycloak-Pfad verwendet `getKeycloakTokenData()` zum Base64-Dekodieren des JWT-Payloads und prüft darauf Audience/Gruppen, ohne an dieser Stelle die kryptografische Signatur zu verifizieren. Vor produktivem Einsatz muss dieser Pfad auf eine verifizierende Dekodierung mit dem Provider-Public-Key beziehungsweise JWKS umgestellt und durch Negativtests gegen manipulierte Tokens abgesichert werden.
- Access-, ID-, Refresh- und Authorization-Tokens niemals vollständig loggen.
- `no_login_required` durch CI-/Deployment-Policy für Produktion verbieten.
- Datenbankkonten nach Least Privilege einrichten und getrennte Konten pro Umgebung verwenden.
- Plugin-Verzeichnisse nur für den Service-Account schreibbar machen; dynamische Bibliotheken vor Deployment signieren oder per Hash verifizieren.
- Reverse Proxy, TLS, Request-Limits, Rate Limits und Security Header konfigurieren.
- `cargo audit`, SBOM-Erzeugung und Container-Scanning in CI integrieren.
- Personenbezogene beziehungsweise medizinische Daten in Logs, Testdaten und Exports minimieren und verschlüsseln.

### Empfohlene Ignore-Regeln

Ergänzend zu den bereits vorhandenen Regeln:

```gitignore
.env
.env.*
*.local
*.bak
.DS_Store
__MACOSX/
Docker/ghcr.login
Config/config.json
Config/config_local*.json
Config/config_prod.local.json
**/database.ini
**/database.local.ini
log/
deployment/
target/
*.zip
```

```dockerignore
.git
.github
.vscode
target
log
deployment
*.zip
*.bak
.DS_Store
__MACOSX
Docker/ghcr.login
Config/config.json
Config/config_local*.json
**/*.ini
```

Bereits versionierte Dateien bleiben trotz `.gitignore` verfolgt; sie müssen mit `git rm --cached` und gegebenenfalls einem History-Rewrite entfernt werden.

## Troubleshooting

### `Preparing failed: correct main configuration is missing`

Prüfen:

```bash
printf '%s\n' "$EZFBACKEND_HOME"
ls -l "$EZFBACKEND_HOME/deployment/config.json"
```

`deployment/config.json` muss dem vollständigen `MainConfig`-Schema entsprechen und ein nicht leeres `function_modules` enthalten.

### Plugin wird nicht gefunden

```bash
PROFILE=release   # oder debug
find "$EZFBACKEND_HOME/deployment/$PROFILE/plugins" -maxdepth 3 -type f -print
```

Prüfen:

- stimmt das Profil mit dem Binary überein?
- stimmt die Endung `.so`, `.dylib` oder `.dll`?
- liegt das Domain-Plugin direkt unter `plugins/`?
- liegt das Datenbank-Plugin im passenden Unterverzeichnis?
- exportiert die Bibliothek `Instantiate`?
- sind alle nativen Abhängigkeiten verfügbar?

Linux-Hilfe:

```bash
ldd deployment/release/plugins/libProcessTracker.so
ldd deployment/release/plugins/database/MolgenDB/libMolgenDB.so
```

macOS-Hilfe:

```bash
otool -L deployment/release/plugins/libProcessTracker.dylib
```

### `/version` liefert einen Fehler

Der Endpoint führt einen separaten Prozess aus. Prüfen:

```bash
jq -r '.servicelocation' deployment/config.json
ls -l "$EZFBACKEND_HOME/target/release/BackendSrv"
"$EZFBACKEND_HOME/target/release/BackendSrv" -V
```

`servicelocation` muss einen führenden beziehungsweise abschließenden Slash so enthalten, dass die einfache String-Verkettung im Code einen gültigen Pfad ergibt.

### API läuft, aber Route ist 404

- `baseUrlExtension` in `deployment/config.json` prüfen.
- Datenrouten unter `${baseUrlExtension}` aufrufen.
- Login-Routen `/login`, `/redirect`, `/logout` und `/isAuthenticated` am Root aufrufen.
- Feature-Auswahl und Startlogs prüfen.

### Query wird nur teilweise gelesen

Den inneren Query-Wert URL-kodieren:

```bash
curl --get "$BASE_URL/getProcessById" \
  --data-urlencode 'query=template=false&pid=PROCESS_VALUE_ID'
```

### Login-Redirect-Schleife oder fehlendes Cookie

- Redirect-URI im Provider exakt mit `oiredirectendpoint` vergleichen.
- Domain, HTTPS, `secureCookie` und Browser-Cookie-Regeln prüfen.
- Systemzeit von Backend und Provider synchronisieren.
- Realm, Client ID, Client Secret, Token-Endpunkt und Claim-Mapping prüfen.
- Proxy-Header und öffentliche URL am Reverse Proxy korrekt setzen.

### `make.sh` kann Bibliothek nicht verschieben

- `EZFBACKEND_SHAREDLIBS` korrekt setzen.
- Sicherstellen, dass der gesamte Workspace und damit alle `cdylib`-Crates gebaut wurden.
- Exakten Dateinamen unter `target/debug` oder `target/release` prüfen.
- Frühere `mv`-Vorgänge können die Datei bereits aus `target` entfernt haben; dann neu bauen.

### OIDC-Callback erreicht den Backenddienst nicht

Der mitgelieferte `Caddyfile` matcht `POST /redirect`, während Rocket `GET /redirect` registriert. Matcher auf die tatsächlich verwendete GET-Methode anpassen oder den gesamten Callback-Pfad ohne widersprüchlichen Methodenfilter proxien.

### Docker-Container bleibt aktiv, aber Port 8081 antwortet nicht

Das ist beim Standard-`CMD` erwartbar: Der Container führt nur `tail -f /dev/null` aus. Backend-Binary explizit starten oder den Image-Entrypoint anpassen.

## Entwicklungshinweise

- Rust-Namenskonventionen sind im bestehenden Code teilweise absichtlich nicht idiomatisch; viele öffentliche Typen und JSON-Felder sind kompatibilitätsrelevant.
- Vor Änderung eines Query-Namens sowohl Route-Dokumentation als auch `UriQueryKey`/`UriExtensionQueryKey` und Authorization-Parsing prüfen.
- Neue `MainConfig`-Felder benötigen Aktualisierung aller Umgebungsvorlagen.
- Änderungen an Plugin-Interfaces erfordern einen gemeinsamen Neubau von Host und allen Plugins.
- `make.sh` verwendet `mv` statt `cp` für Shared Libraries. Nach dem Staging fehlen diese Dateien daher im jeweiligen `target`-Root.
- `run_make.sh` löscht Cargo-Zwischenartefakte. Für schnelle lokale Iteration ist `run_make_dev.sh` oder ein gezielter manueller Build oft geeigneter.
- Weitere vorhandene Mermaid-Diagramme liegen unter `docs/`, darunter Sequenzen für Hauptfluss, Login und Logout.

## Lizenz

Die Workspace- und Crate-Metadaten deklarieren `MIT OR Apache-2.0`. Im bereitgestellten Root ist jedoch kein vollständiges Paar entsprechender Lizenztexte erkennbar. Vor externer Distribution sollten die Dateien `LICENSE-MIT` und `LICENSE-APACHE` ergänzt und die Lizenzhinweise eingebetteter Komponenten, insbesondere `odbc-rs` und `welds*`, geprüft werden.

## Projektverantwortliche laut Crate-Metadaten

- Anselm Hoppmann
- Georg Kohnke
- Frederik Voigt
- Jonas Gassenschmidt
