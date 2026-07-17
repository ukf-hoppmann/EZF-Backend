# EZF-Backend

`EZF-Backend` ist ein Rust-Workspace für einen domänenspezifischen Backend-Service. Das Projekt stellt eine REST API für Patienten-, Prozess-, Formular- und View-Daten bereit, unterstützt Plugin-basierte Use-Cases und kann gegen unterschiedliche Datenbank-Backends gebaut werden.

Der Service besteht aus mehreren Crates, die gemeinsam als Workspace gebaut werden. Der zentrale Einstiegspunkt ist `BackendSrv`; die HTTP-Endpunkte werden über `UserApi` bereitgestellt.

---

## Inhalt

- [Features](#features)
- [Architektur](#architektur)
- [Projektstruktur](#projektstruktur)
- [Voraussetzungen](#voraussetzungen)
- [Konfiguration](#konfiguration)
- [Build](#build)
- [Starten](#starten)
- [CLI-Nutzung](#cli-nutzung)
- [REST API](#rest-api)
- [Plugins](#plugins)
- [Docker](#docker)
- [Tests und Qualitätssicherung](#tests-und-qualitätssicherung)
- [Sicherheit](#sicherheit)
- [Troubleshooting](#troubleshooting)

---

## Features

- REST API auf Basis von Rocket
- optionale OpenAPI-/Swagger-Unterstützung
- optionaler Login-Zwang über OIDC/Keycloak-ähnlichen Flow
- Patienten-, Prozess-, Formular- und View-Abfragen
- Persistenz-Endpunkte für Prozessformulare, rekursive Formulare, Patienten und Prozess-Templates
- Plugin-Architektur für domänenspezifische Funktionen
- Datenbank-Unterstützung über konfigurierbare Features, z. B. MSSQL, MySQL oder ODBC
- Import und Export von JSON-Dateien über CLI
- Deployment-Verzeichnis mit dynamisch geladenen Plugins
- CORS-, Cookie- und Auth-Konfiguration über JSON-/Rocket-Konfiguration

---

## Architektur

Der Workspace ist modular aufgebaut:

| Crate / Verzeichnis | Aufgabe |
|---|---|
| `BackendSrv` | Binärer Einstiegspunkt, CLI, Start der REST API, Import/Export, DB-Test |
| `UserApi` | REST API, Auth-/Request-Guards, OpenAPI/Swagger, API-Startlogik |
| `UseCases` | Anwendungsfälle und Plugin-Anbindung |
| `Common` | Logging, Netzwerk, Datenbank-Utilities, JWT-/Auth-Hilfen, allgemeine Funktionen |
| `Entities` | Domänenmodelle, DTOs, Repository-Interfaces, Persist-/Error-Typen |
| `Infrastructure` | Konfiguration, Datenquellen, Handler-Erzeugung, Startup-Vorbereitung |
| `Plugins/Panels` | Panel-Plugin |
| `Plugins/ProcessTracker` | Prozess-/Formularlogik und Import-/Export-Funktionalität |
| `Plugins/Database/MolgenDB` | Datenbank-Plugin für MolgenDB |
| `Plugins/Database/Onkostar` | Datenbank-Plugin für Onkostar |
| `welds`, `welds-macros`, `welds-connections` | interne/angepasste Datenbank- und ORM-Komponenten |
| `odbc-rs` | ODBC-Anbindung |

Empfohlene Schichtung:

```text
REST API / CLI
    -> UserApi / BackendSrv
        -> UseCases
            -> Infrastructure
                -> Common / Entities
                    -> DB-Adapter / Plugins
```

---

## Projektstruktur

```text
EZF-Backend/
├── BackendSrv/                  # Binary crate / Service-Einstiegspunkt
├── UserApi/                     # Rocket REST API
├── Common/                      # gemeinsame Utilities
├── Entities/                    # Domänenmodelle und DTOs
├── Infrastructure/              # Konfiguration und Datenquellen
├── UseCases/                    # Use-Case-Schicht
├── Plugins/
│   ├── Panels/
│   ├── ProcessTracker/
│   └── Database/
│       ├── MolgenDB/
│       └── Onkostar/
├── Config/                      # Umgebungskonfigurationen
├── deployment/                  # Runtime-/Deployment-Artefakte
├── Docker/                      # Dockerfiles und Container-Skripte
├── Queries/                     # SQL-Hilfsskripte
├── docs/                        # Diagramme, Beispiele, Testdaten
├── Rocket.toml                  # Rocket-Konfiguration
├── Cargo.toml                   # Workspace-Konfiguration
└── Cargo.lock
```

---

## Voraussetzungen

### Lokal

- Rust Toolchain mit Unterstützung für Edition 2024
- Cargo
- OpenSSL/native TLS Build-Abhängigkeiten, falls native TLS verwendet wird
- Datenbank-Treiber passend zum gewählten Backend
- optional: `unixODBC` / ODBC-Treiber bei ODBC-Builds
- optional: Docker für Container-Builds
- optional: Caddy oder Reverse Proxy für lokale HTTPS-/Redirect-Setups

### Empfohlene Rust-Tools

```bash
rustup update
rustup component add rustfmt clippy
cargo install cargo-audit
cargo install cargo-deny
```

---

## Konfiguration

Die Hauptkonfiguration liegt unter `Config/`. Übliche Dateien sind:

```text
Config/config.json
Config/config_dev.json
Config/config_test.json
Config/config_prod.json
Config/config_local.json
```

Zur Laufzeit wird typischerweise `Config/config.json` verwendet. Für Docker-/Prod-Builds wird diese Datei häufig aus einer Umgebungsvorlage kopiert.

### Wichtige Konfigurationsbereiche

| Schlüssel | Bedeutung |
|---|---|
| `function_modules` | Mapping von Use-Cases auf Plugin-Module |
| `allowedOrigins` | erlaubte CORS-Origins |
| `servicelocation` | Pfad zum gebauten Backend-Binary |
| `deploymentlocation` | Deployment-Verzeichnis |
| `loglevel` | Log-Level |
| `domain` | Cookie-/Auth-Domain |
| `secureCookie` | Cookie nur über HTTPS senden |
| `httpOnlyCookie` | Cookie für JavaScript unzugänglich machen |
| `cookieExpireSeconds` | Session-/Cookie-Lebensdauer |
| `baseUrlExtension` | API-Basispräfix, z. B. `/ezfBackend` |
| `systemuser` | technischer Nutzer für `no_login_required`-Betrieb |
| `oi*` | OIDC-/Keycloak-/Token-Konfiguration |

### Beispiel: sichere Konfiguration mit Platzhaltern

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
  "oikeycloakbase": "https://keycloak.example.org",
  "oirealm": "my-realm",
  "oiclientid": "ezf-backend",
  "oiclientsecret": "${OIDC_CLIENT_SECRET}",
  "oiredirectendpoint": "https://api.example.org/redirect",
  "loginurl": "https://api.example.org/login",
  "redirectafterlogin": "https://frontend.example.org/loginCallback",
  "loginauthorizedclient": "https://api.example.org/authorizedclient",
  "systemuser": "system"
}
```

> Hinweis: Secrets wie OIDC Client Secrets, Datenbankpasswörter und Registry-Tokens sollten nicht im Repository liegen. Nutze Secret Stores, Environment-Variablen oder nicht versionierte Runtime-Konfigurationen.

### Rocket-Konfiguration

Rocket wird über `Rocket.toml` konfiguriert. Relevante Werte sind unter anderem:

```toml
[global]
address = "0.0.0.0"
port = 8081
workers = 16
max_blocking = 512

[default.limits]
string = "5 MiB"
```

Für produktive Umgebungen sollte ein eigener `secret_key` gesetzt und nicht im Repository abgelegt werden.

---

## Build

### Standard-Build

```bash
cargo build -p BackendSrv
```

### Release-Build

```bash
cargo build -p BackendSrv --release
```

### Build mit expliziten Features

Die optimierte Projektstruktur verwendet Cargo-Features für Login, Swagger, Docker und Datenbank-Backend.

Standardmäßig empfohlen:

```bash
cargo build -p BackendSrv --release \
  --features swagger,docker,db_mssql,login_required
```

Ohne Login-Zwang, ohne Swagger:

```bash
cargo build -p BackendSrv --release \
  --no-default-features \
  --features noswagger,docker,db_mssql,no_login_required
```

Lokaler Build ohne Docker-Kontext:

```bash
cargo build -p BackendSrv \
  --no-default-features \
  --features swagger,without_docker,db_mssql,login_required
```

ODBC-Build:

```bash
cargo build -p BackendSrv --release \
  --no-default-features \
  --features noswagger,docker,db_odbc,login_required
```

### Legacy-Skript-Build

Das Projekt enthält Build-Skripte, die Umgebungsvariablen auswerten:

```bash
export EZFBACKEND_HOME="$PWD"
export EZFBACKEND_SHAREDLIBS="so"      # Linux: so, macOS: dylib, Windows: dll
export EZFBACKEND_LOGIN_REQUIRED=1
export EZFBACKEND_DOCKERIZED=1
export EZFBACKEND_SWAGGERUI=1

./run_make.sh
```

Für Development-Builds:

```bash
./run_make_dev.sh
```

---

## Starten

### API-Server starten

Nach erfolgreichem Build:

```bash
cargo run -p BackendSrv --release
```

Oder direkt:

```bash
./target/release/BackendSrv
```

Standardmäßig lauscht Rocket auf Port `8081`, sofern nicht anders in `Rocket.toml` konfiguriert.

### Health-/Versionscheck

```bash
curl http://localhost:8081/version
```

Bei konfiguriertem `baseUrlExtension` kann der Pfad über den Reverse Proxy abweichen, z. B.:

```bash
curl https://localhost/ezfBackend/version
```

---

## CLI-Nutzung

`BackendSrv` unterstützt neben dem API-Server auch administrative CLI-Operationen.

### Hilfe anzeigen

```bash
cargo run -p BackendSrv -- --help
```

### Systemuser erstellen oder aktualisieren

```bash
cargo run -p BackendSrv --release -- --sysuser
```

Kurzform:

```bash
cargo run -p BackendSrv --release -- -u
```

### Datenbankverbindung testen

```bash
cargo run -p BackendSrv --release -- --connect
```

Kurzform:

```bash
cargo run -p BackendSrv --release -- -c
```

### JSON-Dateien importieren

Einzeldatei oder kommaseparierte Dateien:

```bash
cargo run -p BackendSrv --release -- --import ./data/template.json --template
```

Verzeichnis importieren:

```bash
cargo run -p BackendSrv --release -- --dir --import ./data/templates --template
```

### JSON-Dateien exportieren

```bash
cargo run -p BackendSrv --release -- --export ./export --template
```

### Exit-Codes

| Code | Bedeutung |
|---:|---|
| `0` | Erfolg |
| `1` | Systemuser-/Usergruppen-Fehler |
| `2` | Importfehler |
| `3` | Exportfehler |
| `4` | Datenbankverbindungstest fehlgeschlagen |
| `5` | Startup-/Konfigurationsfehler |

---

## REST API

Die API wird durch `UserApi` bereitgestellt. Je nach Feature-Set laufen die Endpunkte mit oder ohne Login-Zwang.

### Auth-/Session-Endpunkte

| Methode | Pfad | Beschreibung |
|---|---|---|
| `GET` | `/login` | startet OIDC-/Keycloak-Login |
| `GET` | `/redirect` | verarbeitet OIDC Callback |
| `GET` | `/getLoginUrl` | liefert Login-URL oder Redirect |
| `GET` | `/getLogoutUrl` | liefert Logout-URL |
| `GET` | `/getlogout` | serverseitiger Logout |
| `GET` | `/logout` | Redirect nach Logout |
| `GET` | `/authorizedclient/<firstname>/<lastname>` | Redirect zum Frontend nach erfolgreichem Login |

### Query-Endpunkte

| Methode | Pfad | Beschreibung |
|---|---|---|
| `GET` | `/version` | Backend-Version |
| `GET` | `/getTableRowCount?<query..>` | Anzahl Zeilen einer unterstützten Tabelle |
| `GET` | `/getPatientList?<query>` | Patientenliste |
| `GET` | `/getProcessListById?<query..>` | Prozessliste nach Template-Flag oder Patient |
| `GET` | `/getProcessById?<query..>` | Prozess oder Prozess-Template nach ID |
| `GET` | `/getFormById?<query..>` | Formular nach Prozess-/Form-ID |
| `GET` | `/getRecursiveFormById?<query..>` | rekursive Formularstruktur |
| `GET` | `/getFieldExtension?<query..>` | Field Extensions |
| `GET` | `/getViewByProcessIdRowCount?<query..>` | Anzahl View-Zeilen zu Prozess |
| `GET` | `/getViewByProcessId?<query..>` | View-Daten zu Prozess |

Beispiele:

```bash
curl 'http://localhost:8081/getPatientList?query=table=patients'
```

```bash
curl 'http://localhost:8081/getProcessListById?query=template=true&includeinactives=false'
```

```bash
curl 'http://localhost:8081/getProcessById?query=template=false&pid=<processValueId>'
```

```bash
curl 'http://localhost:8081/getFormById?query=template=false&pid=<processValueId>&fid=<formId>'
```

### Persist-Endpunkte

| Methode | Pfad | Body | Beschreibung |
|---|---|---|---|
| `POST` | `/persistLogFromUi` | `LogFromUx` | UX-/Frontend-Log persistieren |
| `POST` | `/persistProcessTemplate` | JSON Template | Prozess-Template importieren |
| `POST` | `/persistProcessForm` | `WrapupProcess` | Prozessformular speichern |
| `POST` | `/persistRecursiveProcessForm` | `WrapupRecursiveProcess` | rekursives Kindformular speichern |
| `POST` | `/persistPatient` | `WrapupPatient` | Patient speichern |

Beispiel:

```bash
curl -X POST 'http://localhost:8081/persistProcessTemplate' \
  -H 'Content-Type: application/json' \
  --data-binary @process_template.json
```

### Swagger / OpenAPI

Wenn mit Swagger-Feature gebaut wird, stellt `UserApi` die OpenAPI-Dokumentation bereit. Der genaue Pfad hängt von der `UserApi`-Startkonfiguration ab. Prüfe im laufenden Service die registrierten Routen oder die Rocket-Logs beim Start.

---

## Plugins

Plugins werden über `function_modules` in der Konfiguration den fachlichen Operationen zugeordnet.

Beispielhaftes Mapping:

```json
{
  "function_modules": [
    [{ "key": "GetTemplateProcessList" }, "ProcessTracker"],
    [{ "key": "GetFieldExtension" }, "ProcessTracker"],
    [{ "key": "PersistProcessForm" }, "ProcessTracker"],
    [{ "key": "DatasetImporter" }, "ProcessTracker"],
    [{ "key": "DatasetExporter" }, "ProcessTracker"]
  ]
}
```

Zur Laufzeit erwartet das Deployment die kompilierten Shared Libraries unterhalb von:

```text
deployment/<profile>/plugins/
deployment/<profile>/plugins/database/MolgenDB/
deployment/<profile>/plugins/database/Onkostar/
```

Je nach Betriebssystem lautet die Endung:

| System | Endung |
|---|---|
| Linux | `.so` |
| macOS | `.dylib` |
| Windows | `.dll` |

---

## Docker

Das Projekt enthält Dockerfiles für unterschiedliche Umgebungen:

```text
Docker/dockerfile_dev
Docker/dockerfile_test
Docker/dockerfile_prod
```

Beispiel:

```bash
bash Docker/Create_docker_image.sh -e dev
```

Produktiv:

```bash
bash Docker/Create_docker_image.sh -e prod
```

Vor einem produktiven Image-Build sollten Secrets aus dem Build-Kontext entfernt bzw. über Docker Secrets, Kubernetes Secrets oder CI/CD Secret Stores injiziert werden.

---

## Tests und Qualitätssicherung

Empfohlene lokale Prüfungen:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo check --workspace
cargo audit
cargo deny check
```

Feature-spezifische Builds:

```bash
cargo check -p BackendSrv --no-default-features \
  --features swagger,without_docker,db_mssql,login_required
```

```bash
cargo check -p BackendSrv --no-default-features \
  --features noswagger,docker,db_mssql,no_login_required
```

```bash
cargo check -p BackendSrv --no-default-features \
  --features noswagger,docker,db_odbc,login_required
```

---

## Sicherheit

### Unbedingt beachten

- Keine Tokens, Passwörter, Client Secrets oder privaten Schlüssel committen.
- `Config/config_prod.json` sollte keine echten Secrets enthalten.
- Plugin-`database.ini`-Dateien sollten nicht versioniert werden, wenn sie Zugangsdaten enthalten.
- `Docker/ghcr.login`, `.env`, `*.env`, `database.ini` und lokale Configs sollten in `.gitignore` / `.dockerignore` stehen.
- Produktive CORS-Origins müssen strikt sein. Kein `localhost` in Produktionskonfigurationen.
- `Rocket.toml` sollte pro Umgebung einen eigenen `secret_key` verwenden.
- JWTs müssen mit Signatur, Issuer, Audience, `exp` und `nbf` validiert werden.
- Authorization-/Access-Tokens dürfen nicht vollständig geloggt werden.
- Session-Cookies sollten `Secure`, `HttpOnly` und eine sinnvolle Ablaufzeit haben.

### Empfohlene `.gitignore`-Ergänzungen

```gitignore
.env
.env.*
*.local
Docker/ghcr.login
Config/config_local*.json
Config/config_prod.local.json
**/database.ini
**/database.local.ini
log/
target/
deployment/
*.bak
.DS_Store
__MACOSX/
```

### Empfohlene `.dockerignore`-Ergänzungen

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
Config/config_local*.json
**/database.ini
**/database.local.ini
```

---

## Troubleshooting

### `BackendSrv` startet nicht

Prüfe:

```bash
cargo run -p BackendSrv --release -- --connect
```

Außerdem prüfen:

- existiert `Config/config.json`?
- stimmen `deploymentlocation` und `servicelocation`?
- sind die Plugin-Libraries im erwarteten Deployment-Verzeichnis?
- ist `Rocket.toml` im Arbeitsverzeichnis verfügbar?

### Login funktioniert nicht

Prüfe:

- `oikeycloakbase`
- `oirealm`
- `oiclientid`
- OIDC Client Secret über sichere Secret-Quelle
- `oiredirectendpoint`
- `redirectafterlogin`
- Keycloak Redirect URI
- Cookie-Domain und HTTPS-Setup

### CORS-Fehler im Frontend

Prüfe:

- `allowedOrigins`
- Protokoll (`http` vs. `https`)
- Port des Frontends
- Reverse-Proxy-Header
- ob Credentials/Cookies verwendet werden

### Plugin wird nicht gefunden

Prüfe:

- korrekte Shared-Library-Endung (`so`, `dylib`, `dll`)
- Pfad unter `deployment/<profile>/plugins`
- `function_modules`-Mapping
- Dateirechte der Plugin-Dateien

### ODBC-/DB-Verbindung schlägt fehl

Prüfe:

- installierte ODBC-Treiber
- DSN / Connection String
- Datenbank-Firewall
- TLS-/Zertifikatsanforderungen
- User-/Passwort-Secret
- Feature-Auswahl beim Build

---

## Entwicklungshinweise

- Bevorzugt idiomatische Rust-Namen für neue Funktionen verwenden (`snake_case`).
- Legacy-CamelCase-Funktionen nur als Kompatibilitätswrapper behalten.
- Keine `unwrap()`/`expect()` in produktivem Request-/Auth-/DB-Code verwenden.
- Query-Parsing nicht manuell per `split('&')` / `split('=')` implementieren; URL-decodierende Parser verwenden.
- Keine Strings nach `&'static str` leaken. Funktionen sollten in der Regel `&str` akzeptieren.
- Blocking I/O in async Kontexten vermeiden oder explizit über `spawn_blocking` auslagern.
- Für externe HTTP-Aufrufe interne Rust-HTTP-Clients statt Shell-Aufrufe verwenden.

---

## Lizenz

Dieses Projekt ist als `MIT OR Apache-2.0` lizenziert.

---

## Maintainer

Siehe `Cargo.toml` der Workspace-Crates.
