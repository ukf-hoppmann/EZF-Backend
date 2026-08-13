# EZF-Backend

[English documentation](README.md)

`EZF-Backend` ist ein modulares Rust-Backend für Patienten-, Prozess-, Formular- und View-Daten. Es kombiniert eine Rocket-REST-API, OIDC-Login über Keycloak, eine optionale Identitätsableitung aus einem von Keycloak vermittelten LDAP-/ADFS-Boundary-Token, serverseitige Sessions, Keycloak-UMA-Autorisierung, administrative Import-/Export-Kommandos sowie dynamisch geladene Domain- und Datenbank-Plugins.

Diese Dokumentation beschreibt den hochgeladenen Projektstand mit Workspace-Version **3.0.14** und Rust-Edition **2024**.

> [!CAUTION]
> **Das hochgeladene Archiv darf nicht unverändert deployed werden.** Es enthält umgebungsspezifische Konfigurationen, eine erzeugte Rocket-Secret-Datei, Datenbankkonfigurationen, Hilfsdateien für Registry-Zugriffe, Logdateien und Git-Metadaten. Alle Zugangsdaten, die jemals im Archiv oder in dessen Historie gespeichert waren, müssen als offengelegt behandelt werden: widerrufen beziehungsweise rotieren, aus Repository und Image-Build-Kontext entfernen und über einen geschützten Laufzeit-Secret-Mechanismus bereitstellen.

## Inhalt

- [Überblick](#überblick)
- [Architektur](#architektur)
- [Projektstruktur](#projektstruktur)
- [Voraussetzungen](#voraussetzungen)
- [Schnellstart](#schnellstart)
- [Laufzeitkonfiguration](#laufzeitkonfiguration)
- [Login, Keycloak und LDAP/ADFS](#login-keycloak-und-ldapadfs)
- [Authentifizierungs-Sessions und Token-Refresh](#authentifizierungs-sessions-und-token-refresh)
- [Autorisierung mit Keycloak UMA](#autorisierung-mit-keycloak-uma)
- [REST-API](#rest-api)
- [Administrative CLI](#administrative-cli)
- [Build und Deployment](#build-und-deployment)
- [Plugin-System](#plugin-system)
- [Docker, CI und Reverse Proxy](#docker-ci-und-reverse-proxy)
- [Tests](#tests)
- [Sicherheit und bekannte Einschränkungen](#sicherheit-und-bekannte-einschränkungen)
- [Fehlerbehebung](#fehlerbehebung)
- [Lizenz](#lizenz)

## Überblick

### Zentrale Funktionen

- Rocket-`0.5.1`-HTTP-API mit optionaler OpenAPI-/Swagger-UI
- Build-Modi `login_required` und `no_login_required`
- OIDC Authorization Code Flow über Keycloak
- optionaler Keycloak-Identity-Provider-Hinweis über `kc_idp_hint`
- drei Identitätsquellen: direktes Keycloak, vermitteltes LDAP-/ADFS-Boundary-Token und automatischer Fallback
- RS256-Signaturprüfung anhand von OIDC-Discovery-Metadaten und öffentlichen JWKS-Schlüsseln
- opakes Browser-Session-Cookie mit serverseitiger Tokenablage und Refresh-Verarbeitung
- Gruppenprüfung nach Authentifizierung und feingranulare Keycloak-UMA-Autorisierung
- Patienten-, Prozess-, Formular-, rekursive Formular-, Field-Extension- und View-Operationen
- Session-bezogenes Laden von SNV-Daten und diagnostischer Cache-Zugriff über das Plugin `VariantFilter`
- JSON-Import/-Export und Datenbankverbindungstest über die Kommandozeile
- dynamisch geladene Domain- und Datenbank-Plugins für Linux-, macOS- und Windows-Bibliotheksformate
- Komponenten für Microsoft SQL Server, MySQL/MariaDB, ODBC und ein eingebettetes ORM

### Geprüfter Projektstand

| Eigenschaft                          | Aktueller Wert                                   |
| ------------------------------------ | ------------------------------------------------ |
| Workspace-Version                    | `3.0.14`                                         |
| Rust-Edition                         | `2024`                                           |
| Ausführbares Crate                   | `BackendSrv`                                     |
| HTTP-Framework                       | Rocket `0.5.1`                                   |
| Standard-Listener                    | `0.0.0.0:8081`                                   |
| Aktuelle `baseUrlExtension`-Vorlagen | `/`                                              |
| Standard-Login-Feature               | `login_required`                                 |
| API-Feature in `BackendSrv`          | `swagger`                                        |
| Primäres Datenbankprofil             | `db_mssql`                                       |
| Primär gemapptes Domain-Plugin       | `ProcessTracker`                                 |
| Optional gemapptes Domain-Plugin     | `VariantFilter` nur in Dev-/Prod-/Test-Templates |
| Name des Session-Cookies             | `sid_token`                                      |

Die Build-Skripte verändern Cargo-Manifeste vor dem Kompilieren. Die tatsächlich wirksame Feature-Auswahl kann daher von den im Checkout sichtbaren Werten abweichen.

## Architektur

### Komponentenübersicht

```mermaid
flowchart LR
    Browser[Browser / Frontend]
    Client[API-Client]
    Operator[Operator / CLI]

    subgraph Backend[BackendSrv-Prozess]
        Entry[BackendSrv\nStartup und CLI]
        Rocket[UserApi\nRocket-Routen und CORS]
        Auth[OIDC-Authentifizierung\nSessions und UMA-Guards]
        Calls[ApiCalls und Handler]
        UC[UseCases\nProtokolle und PatientManager]
        PM[PluginManager\nlibloading]
        Infra[Infrastructure\nKonfiguration und Datenquellen]
        Model[Entities\nDTOs und Repositories]
        Shared[Common\nLogging, HTTP- und DB-Helfer]
    end

    subgraph Identity[Identität und Autorisierung]
        KC[Keycloak]
        External[LDAP / ADFS / externer IdP\nhinter Keycloak]
        JWKS[OIDC Discovery und JWKS]
    end

    subgraph DomainPlugins[Domain-Plugins]
        PT[ProcessTracker]
        VF[VariantFilter]
        Panels[Panels]
        SnvCache[(Session-bezogener\nSNV-Cache)]
    end

    subgraph DatabasePlugins[Datenbank-Plugins]
        Molgen[MolgenDB\nMS SQL Server]
        Onkostar[Onkostar\nMySQL]
    end

    MSSQL[(Microsoft SQL Server)]
    MYSQL[(MySQL / MariaDB)]

    Browser --> Rocket
    Client --> Rocket
    Operator --> Entry
    Entry --> Rocket
    Rocket --> Auth
    Auth <--> KC
    KC <--> External
    Auth --> JWKS
    Rocket --> Calls
    Calls --> UC
    Calls --> Infra
    UC --> PM
    PM --> PT
    PM --> VF
    PM --> Panels
    PT --> Molgen
    VF --> Molgen
    VF --> SnvCache
    PM -. verfügbares Datenbank-Plugin .-> Onkostar
    Molgen --> MSSQL
    Onkostar --> MYSQL
    Infra --> Model
    UC --> Model
    Shared --> Rocket
    Shared --> UC
    Shared --> Infra
```

### Zuständigkeiten im Workspace

| Crate oder Verzeichnis                                                | Zuständigkeit                                                                                                          |
| --------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| `BackendSrv`                                                          | ausführbarer Einstiegspunkt, CLI-Parsing, CLI-Secret-Autorisierung, Startup, Import/Export, Verbindungstest, API-Start |
| `UserApi`                                                             | Rocket-Routen, Request-Guards, OIDC, Sessions, Keycloak-UMA-Autorisierung, CORS, Responses, OpenAPI                    |
| `UseCases`                                                            | Protokolle, `PatientManager`, Plugin-Schnittstellen, dynamischer Plugin-Manager, Operations-Dispatch                   |
| `Infrastructure`                                                      | Laden der Hauptkonfiguration, Erzeugung von Datenquellen, konkrete Operationsverdrahtung                               |
| `Entities`                                                            | Domain-Modelle, DTOs, Repository-Objekte, Konfigurationsschema, Persistenz-Wrapper, Fehler                             |
| `Common`                                                              | Logging, HTTP-Helfer, Pfade, Datenbankabstraktionen, ODBC-/MSSQL-/MySQL-Unterstützung                                  |
| [`Plugins/ProcessTracker`](Plugins/ProcessTracker/README_DE.md)       | primärer Domain-Router für Prozess-, Formular-, View-, Persistenz-, Import- und Exportoperationen                      |
| [`Plugins/VariantFilter`](Plugins/VariantFilter/README_DE.md)         | SNV-Laden, Validierung, Variant-Ableitung und Session-bezogener In-Memory-Cache                                        |
| [`Plugins/Panels`](Plugins/Panels/README_DE.md)                       | generischer Domain-Operations-Wrapper; gebaut und gestaged, aber derzeit nicht gemappt                                 |
| [`Plugins/Database/MolgenDB`](Plugins/Database/MolgenDB/README_DE.md) | Microsoft-SQL-Server-Plugin für ProcessTracker und VariantFilter                                                       |
| [`Plugins/Database/Onkostar`](Plugins/Database/Onkostar/README_DE.md) | MySQL-basierte Patienten-Identifier-Quelle; verfügbar, aber von aktuellen ProcessTracker-Buildern nicht ausgewählt     |
| `welds*`                                                              | eingebettete/angepasste ORM- und Datenbankverbindungs-Crates                                                           |
| `odbc-rs`                                                             | eingebetteter ODBC-Wrapper                                                                                             |

Alle fünf Plugin-Crates sind Workspace-Mitglieder. Die Laufzeitaktivierung wird davon getrennt über die gestagten Bibliotheken und die `function_modules`-Einträge der ausgewählten Konfiguration gesteuert. `VariantFilter` ist in `config_dev.json`, `config_prod.json` und `config_test.json` gemappt, nicht jedoch in `config.json`, `config_dev_swagger.json` oder der eingecheckten `deployment/config.json`.

> [!NOTE]
> `VariantFilter` deklariert derzeit Paketversion `3.0.13`, während Workspace und übrige Plugin-Pakete bei `3.0.14` liegen. Vor dem nächsten gemeinsamen Release sollte die Version angeglichen werden.

### Ablauf einer Domain-Anfrage

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant R as Rocket-Route
    participant G as Authentifizierungs-/Autorisierungs-Guards
    participant H as Handler / ApiCalls
    participant U as UseCases
    participant P as Domain-Plugin
    participant D as Datenbank-Plugin
    participant DB as Datenbank

    C->>R: GET oder POST mit sid_token-Cookie
    R->>G: Route, Methode, Pfad, Query
    G->>G: Session, JWTs, Gruppen und Berechtigung prüfen
    G->>H: Authentifizierter Benutzer und validierte Eingaben
    H->>U: Protokoll erstellen und ausführen
    U->>P: function_modules-Mapping auflösen
    P->>D: Datenbankprotokoll erstellen
    D->>DB: Query oder Persistenz
    DB-->>D: Ergebnis
    D-->>P: Repository / Response
    P-->>H: OperationResponse oder ErrorData
    H-->>C: JSON und HTTP-Status
```

### Laufzeitstruktur

Der Dienst löst Pfade relativ zu `EZFBACKEND_HOME` auf. Die Hauptkonfiguration wird aus `deployment/config.json` geladen; Plugins werden nach Build-Profil ausgewählt und über `function_modules` aktiviert.

```text
$EZFBACKEND_HOME/
├── Rocket.toml
├── deployment/
│   ├── config.json
│   ├── debug/
│   │   └── plugins/
│   │       ├── libProcessTracker.<ext>
│   │       ├── libVariantFilter.<ext>
│   │       ├── libPanels.<ext>
│   │       └── database/
│   │           ├── MolgenDB/
│   │           │   ├── libMolgenDB.<ext>
│   │           │   ├── config.json
│   │           │   └── database.ini
│   │           └── Onkostar/
│   │               ├── libOnkostar.<ext>
│   │               ├── config.json
│   │               └── database.ini
│   └── release/
│       └── plugins/                  # gleiche Struktur für Release
└── .secrets/
    └── rocket.secret-key             # Laufzeit-Secret; nie committen oder archivieren
```

Jedes Plugin-Verzeichnis enthält eine englische `README.md` und eine deutsche `README_DE.md` mit Konfiguration, Funktionen, Build-Kommandos, Tests und Plugin-spezifischen Einschränkungen.

## Projektstruktur

```text
EZF-Backend/
├── BackendSrv/                 # Executable und administrative CLI
├── UserApi/                    # Rocket-API, Auth-Guards, CORS, OpenAPI
├── UseCases/                   # Protokolle, PatientManager, Plugin-System
├── Infrastructure/            # Konfiguration und Datenquellen
├── Entities/                  # Modelle, Repositories, Konfigurationsschema
├── Common/                    # gemeinsamer Netzwerk-, Logging- und DB-Code
├── Plugins/
│   ├── ProcessTracker/        # Domain-Router; README.md + README_DE.md
│   ├── VariantFilter/         # SNV-Domain/Cache; README.md + README_DE.md
│   ├── Panels/                # generischer Domain-Wrapper; README.md + README_DE.md
│   └── Database/
│       ├── MolgenDB/          # MS SQL Server; README.md + README_DE.md
│       └── Onkostar/          # MySQL; README.md + README_DE.md
├── Config/                    # umgebungsspezifische Hauptkonfigurations-Templates
├── Docker/                    # aktuelle Dev-/Test-/Produktions-Dockerfiles
├── Queries/                   # SQL-Wartungs- und Analyseskripte
├── TestData/                  # Beispieldaten
├── docs/                      # Diagramme, Beispiele, Testfälle, Keycloak-Hinweise
├── welds*/                    # ORM-Komponenten
├── odbc-rs/                   # ODBC-Komponente
├── 02-ezf-backend.sh          # Secret-bewusster Kommando-Wrapper
├── run_make.sh                # Release-Build und Staging
├── run_make_dev.sh            # Debug-/Release-Build und Staging
├── set_enviro.sh              # Manifest- und Umgebungsänderung
└── make.sh                    # Staging der Deployment-Artefakte
```

## Voraussetzungen

- Rust-Toolchain mit Unterstützung der Rust-Edition 2024 und Cargo
- C-/C++-Buildwerkzeuge, Linker, `pkg-config` und je nach Abhängigkeiten `libclang`
- ODBC-Runtime/-Entwicklungspakete und passender SQL-Server-Treiber für MolgenDB
- MySQL-/MariaDB-Client- und Entwicklungspakete beim Build/Betrieb von Onkostar
- Zugriff auf die konfigurierten Datenbanken für Integrationstests und Betrieb
- Keycloak für Builds mit `login_required`
- ein OIDC-fähiger Upstream-Provider für den LDAP-/ADFS-Boundary-Modus
- OpenSSL-CLI für `02-ezf-backend.sh init`
- optional Docker, Caddy, tmux und Zugriff auf GitHub Container Registry

Unter Linux wird für das Staging normalerweise `EZFBACKEND_SHAREDLIBS=so` verwendet, unter macOS `dylib`. Der vorhandene Shell-Workflow bietet keinen vollständigen Windows-Buildpfad.

## Schnellstart

### 1. Projektumgebung setzen

```bash
export EZFBACKEND_HOME="$PWD"
export EZFBACKEND_SHAREDLIBS=so       # unter macOS: dylib
export EZFBACKEND_DOCKERIZED=0
export EZFBACKEND_SWAGGERUI=1
export EZFBACKEND_LOGIN_REQUIRED=1
```

### 2. Konfiguration auswählen und bereinigen

```bash
cp Config/config_dev_swagger.json Config/config.json
```

Alle umgebungsspezifischen URLs und Secret-Werte ersetzen. `Config/config.json` und Datenbankdateien namens `database.ini` dürfen nicht committed werden.

### 3. Rocket-Secret erzeugen

```bash
chmod 700 02-ezf-backend.sh
./02-ezf-backend.sh init
./02-ezf-backend.sh status
```

Der Wrapper erzeugt `.secrets/rocket.secret-key` mit restriktiven Rechten und übergibt denselben Wert als `ROCKET_SECRET_KEY` sowie als Nachweis für geschützte CLI-Kommandos.

### 4. Bauen und stagen

Development und Release:

```bash
./run_make_dev.sh
```

Nur Release:

```bash
./run_make.sh
```

> [!WARNING]
> Das von beiden Skripten aufgerufene `set_enviro.sh` verändert Cargo-Manifeste per `sed` und erzeugt `.bak`-Dateien. Nach jedem Build `git diff` prüfen. `run_make.sh` erzwingt derzeit `login_required`; nur `run_make_dev.sh` wertet `EZFBACKEND_LOGIN_REQUIRED=0` aus.

### 5. Server starten

```bash
./02-ezf-backend.sh server
```

Der Wrapper sucht nacheinander nach einem expliziten `EZFBACKEND_BINARY`, `deployment/release/run.sh`, `target/release/BackendSrv` oder einem `BackendSrv` im Projektstamm. Die aktuelle `run_backend`-Implementierung führt den von `status` angezeigten Cargo-Fallback **nicht** aus; eine ausführbare Binärdatei muss vorhanden sein.

Mit dem aktuellen Root-Prefix ist ein direkter HTTP-Test:

```bash
curl --fail http://127.0.0.1:8081/version
```

In der mitgelieferten `Rocket.toml` ist TLS nicht aktiv. Produktives TLS muss über einen korrekt konfigurierten Reverse Proxy oder explizite Rocket-TLS-Einstellungen erfolgen.

## Laufzeitkonfiguration

### Konfigurationsdateien

Das Projekt enthält folgende Hauptvorlagen:

```text
Config/config.json
Config/config_dev.json
Config/config_dev_swagger.json
Config/config_prod.json
Config/config_test.json
```

`make.sh` kopiert `Config/config.json` nach `deployment/config.json`. Der Startup sucht zunächst fest unter `EZFBACKEND_HOME/deployment/config.json`; `deploymentlocation` steht erst nach dem erfolgreichen Laden dieser Datei zur Verfügung.

### Allgemeine Felder

| Feld                  | Bedeutung                                                                   |
| --------------------- | --------------------------------------------------------------------------- |
| `function_modules`    | ordnet Anwendungsoperationen Domain-Plugin-Namen zu                         |
| `authorization_lists` | klassifiziert Endpunktpfade für Authentifizierungs-/UMA-Verhalten           |
| `allowedOrigins`      | exakte CORS-Origin-Allowlist; Credentials sind aktiviert                    |
| `servicelocation`     | Binärpfad für versionsbezogene Logik                                        |
| `deploymentlocation`  | Deployment-Pfad für OIDC-HTTP-Helfer und Laufzeitoperationen                |
| `loglevel`            | Anwendungs-Loglevel                                                         |
| `domain`              | optionale Cookie-Domain                                                     |
| `secureCookie`        | setzt das `Secure`-Flag für Session-/State-Cookies                          |
| `httpOnlyCookie`      | setzt das `HttpOnly`-Flag für das Session-Cookie                            |
| `cookieExpireSeconds` | Lebenszeit von serverseitiger Session und Browser-Cookie                    |
| `baseUrlExtension`    | Mount-Prefix für Domain-Routen und Swagger; aktuelle Vorlagen verwenden `/` |
| `systemuser`          | Identität im Modus `no_login_required` und bei administrativen Operationen  |

### Authentifizierungsfelder

| Feld                          | Bedeutung und Betriebshinweise                                                                                                                                                                   |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `preferredidp`                | optionaler Keycloak-Identity-Provider-Alias. Wenn gesetzt, sendet `/login` ihn als `kc_idp_hint`; `null` oder weggelassen nutzt den normalen Keycloak-Login beziehungsweise die Provider-Auswahl |
| `oiidentitysource`            | Identitätsmodus; empfohlene Werte: `keycloak`, `ldap` oder `auto`                                                                                                                                |
| `oiallowinsecuretls`          | deaktiviert bei `true` die Zertifikatsprüfung für OIDC-Aufrufe; nur Entwicklung                                                                                                                  |
| `oiuserkeys`                  | Semikolon-getrenntes Claim-Mapping: ID; primärer Benutzername; Fallback-Benutzername; Vorname; Nachname                                                                                          |
| `oiusergroupkeys`             | Gruppen-Claim-Name, gefolgt von erlaubten Gruppen, jeweils mit Semikolon getrennt                                                                                                                |
| `oildapconfigurationendpoint` | OIDC-Discovery-URL zur Validierung des Broker-/Boundary-Identity-Tokens                                                                                                                          |
| `oikeycloakbase`              | Keycloak-Basis-URL                                                                                                                                                                               |
| `oirealm`                     | Keycloak-Realm                                                                                                                                                                                   |
| `oiclientid`                  | vertrauliche OIDC-Client-ID und Keycloak-UMA-Audience                                                                                                                                            |
| `oiclientsecret`              | Secret des vertraulichen Clients; geschützt injizieren                                                                                                                                           |
| `oiredirectendpoint`          | exakte Callback-URL für Authorization und Token Exchange                                                                                                                                         |
| `oiuserinfo`                  | Template für den Keycloak-Userinfo-Endpunkt                                                                                                                                                      |
| `oilogoutendpoint`            | Template für die Keycloak-Logout-URL                                                                                                                                                             |
| `oiauthendpoint`              | Template für den Keycloak-Authorization-Endpunkt                                                                                                                                                 |
| `oikeycloaktokenendpoint`     | Template für Code Exchange, Refresh und UMA-Entscheidungen                                                                                                                                       |
| `oildaptokenendpoint`         | Keycloak-Broker-Endpunkt, der das Upstream-Boundary-Token liefert                                                                                                                                |
| `loginurl`                    | URL, die `getLoginUrl` zurückgibt                                                                                                                                                                |
| `redirectafterlogin`          | Ziel nach Callback sowie der Root-Route `/logout`                                                                                                                                                |
| `oisidkey`, `oisecretkeys`    | beibehaltene Schema-/Legacy-Felder; der aktive JWT-Verifier verwendet sie nicht                                                                                                                  |

> [!IMPORTANT]
> Das aktuelle Parsing von `oiidentitysource` ist absichtlich tolerant: `keycloak`/`kc` wählt Keycloak, `auto`/`hybrid`/`mixed` den automatischen Modus und **jeder andere Wert** den LDAP-Boundary-Modus. Die dokumentierten Werte exakt verwenden, damit ein Tippfehler das Authentifizierungsverhalten nicht unbemerkt ändert.

### Audience-Overrides

Der Verifier verlangt immer eine nicht leere Audience. Umgebungsvariablen haben in folgender Reihenfolge Vorrang vor `oiclientid`:

| Token                        | Priorität der Overrides                                                                                           |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Keycloak-ID-Token            | `OIDC_ID_TOKEN_AUDIENCE`, `KEYCLOAK_ID_TOKEN_AUDIENCE`, `AUTH_ID_TOKEN_AUDIENCE`, danach `oiclientid`             |
| Keycloak-Access-Token        | `OIDC_ACCESS_TOKEN_AUDIENCE`, `KEYCLOAK_ACCESS_TOKEN_AUDIENCE`, `AUTH_ACCESS_TOKEN_AUDIENCE`, danach `oiclientid` |
| LDAP-/ADFS-Boundary-ID-Token | das vom Broker-Token-Endpunkt gelieferte Feld `resource`                                                          |

### Sicheres Beispiel: direkte Keycloak-Identität

```json
{
  "preferredidp": null,
  "oiidentitysource": "keycloak",
  "oiallowinsecuretls": false,
  "oikeycloakbase": "https://keycloak.example.org",
  "oirealm": "ezf",
  "oiclientid": "ezf-backend",
  "oiclientsecret": "${INJECT_AT_RUNTIME}",
  "oiredirectendpoint": "https://backend.example.org/redirect",
  "oiuserinfo": "{}/realms/{}/protocol/openid-connect/userinfo",
  "oiauthendpoint": "{}/realms/{}/protocol/openid-connect/auth",
  "oikeycloaktokenendpoint": "{}/realms/{}/protocol/openid-connect/token",
  "oilogoutendpoint": "{}/realms/{}/protocol/openid-connect/logout?client_id={}&post_logout_redirect_uri=https://app.example.org/",
  "oiuserkeys": "sub;unique_name;preferred_username;given_name;family_name",
  "oiusergroupkeys": "groups;et-users;mv/onco;mv/humgen"
}
```

### Sicheres Beispiel: über Keycloak vermitteltes LDAP-/ADFS-Boundary-Token

```json
{
  "preferredidp": "corporate-idp",
  "oiidentitysource": "ldap",
  "oiallowinsecuretls": false,
  "oikeycloakbase": "https://keycloak.example.org",
  "oirealm": "ezf",
  "oiclientid": "ezf-backend",
  "oiclientsecret": "${INJECT_AT_RUNTIME}",
  "oiredirectendpoint": "https://backend.example.org/redirect",
  "oildapconfigurationendpoint": "https://adfs.example.org/adfs/.well-known/openid-configuration",
  "oildaptokenendpoint": "{}/realms/{}/broker/corporate-idp/token",
  "oiuserkeys": "sub;unique_name;preferred_username;given_name;family_name",
  "oiusergroupkeys": "groups;et-users;mv/onco;mv/humgen"
}
```

Das Backend ersetzt `${INJECT_AT_RUNTIME}` nicht selbst. Der Platzhalter bedeutet lediglich, dass ein Deployment-Prozess den echten Wert geschützt bereitstellen oder eine geschützte Konfigurationsdatei erzeugen muss.

## Login, Keycloak und LDAP/ADFS

### Begriffsklärung: kein direkter LDAP-Bind in BackendSrv

Trotz Namen wie `oildaptokenendpoint` öffnet das Backend **keine** LDAP-Verbindung, führt keinen Bind mit einem Service-Account aus und durchsucht kein LDAP-Verzeichnis. Der Browser startet immer am Authorization-Endpunkt von Keycloak.

Im LDAP-/ADFS-Modus gilt:

1. Keycloak authentifiziert den Benutzer selbst oder leitet zu einem in Keycloak konfigurierten Identity Provider weiter.
2. Der Identity-Provider-Alias kann über `preferredidp`/`kc_idp_hint` vorgegeben werden.
3. Nach dem normalen Keycloak-Code-Exchange ruft BackendSrv mit dem Keycloak-Access-Token den Broker-Token-Endpunkt auf.
4. Keycloak liefert ein Upstream-/Boundary-`id_token` und dessen `resource`-Audience.
5. BackendSrv validiert dieses Token über `oildapconfigurationendpoint` anhand von OIDC Discovery und JWKS.

LDAP-Federation, LDAP-Passwortprüfung, ADFS-Anbindung oder die externe OIDC-Broker-Konfiguration gehören zu Keycloak und dem Upstream-Identitätssystem, nicht zu diesem Rust-Dienst.

### Login-Architektur

```mermaid
flowchart LR
    Browser[Browser]
    Login[Backend /login]
    Keycloak[Keycloak-Authorization-Endpunkt]
    IdP[Optionaler LDAP-/ADFS-/externer IdP]
    Callback[Backend /redirect]
    Token[Keycloak-Token-Endpunkt]
    Broker[Keycloak-Broker-Token-Endpunkt]
    KCV[Keycloak Discovery + JWKS]
    BoundaryV[Boundary Discovery + JWKS]
    Session[Serverseitige Session + sid_token-Cookie]

    Browser --> Login
    Login -->|state, redirect_uri, optional kc_idp_hint| Keycloak
    Keycloak <--> IdP
    Keycloak -->|Authorization Code + state| Callback
    Callback --> Token
    Token -->|Access-, ID- und Refresh-Token| Callback
    Callback --> KCV
    Callback -. ldap oder auto .-> Broker
    Broker -. Boundary-ID-Token + resource .-> Callback
    Callback -. ldap oder auto .-> BoundaryV
    Callback --> Session
    Session --> Browser
```

### Ablauf des Authorization Code Flows

```mermaid
sequenceDiagram
    autonumber
    participant B as Browser
    participant API as BackendSrv
    participant KC as Keycloak
    participant UP as Upstream-IdP
    participant JWKS as OIDC Discovery / JWKS

    B->>API: GET /login
    API->>API: Zufälliges state und privates 10-Minuten-Cookie erzeugen
    API-->>B: Redirect zum Keycloak-Auth-Endpunkt
    opt preferredidp ist konfiguriert
        API-->>KC: kc_idp_hint=<alias>
    end
    KC->>UP: Optionale vermittelte Authentifizierung
    UP-->>KC: Ergebnis der Upstream-Authentifizierung
    KC-->>B: Redirect /redirect?code=...&state=...
    B->>API: GET /redirect
    API->>API: state konstantzeitlich vergleichen und Cookie entfernen
    API->>KC: Code mit Client-Credentials tauschen
    KC-->>API: access_token, optional id_token, refresh_token
    API->>JWKS: Keycloak Discovery und Signaturschlüssel laden
    opt LDAP-Boundary- oder Auto-Modus
        API->>KC: GET Broker-Token-Endpunkt mit Keycloak-Bearer-Token
        KC-->>API: Boundary-id_token und resource
        API->>JWKS: Boundary Discovery und Signaturschlüssel laden
    end
    API->>API: Signaturen, Claims, Audience und Gruppen prüfen; Benutzer persistieren
    API-->>B: sid_token-Cookie und redirectafterlogin
```

Das State-Cookie ist durch Rocket privat/verschlüsselt, `HttpOnly`, `SameSite=Lax`, verwendet das konfigurierte `Secure`-Flag und läuft nach zehn Minuten ab. Die aktuelle Implementierung nutzt weder PKCE noch eine OIDC-`nonce`; siehe [Sicherheit und bekannte Einschränkungen](#sicherheit-und-bekannte-einschränkungen).

### Identitätsquellen

```mermaid
flowchart TD
    Start[Keycloak-Code-Exchange abgeschlossen]
    Mode{oiidentitysource}
    KC[Keycloak-Identity-Token validieren]
    LDAP[Broker-/Boundary-Token abrufen und validieren]
    Fall{Boundary-Fluss erfolgreich?}
    Session[Keycloak-Access-Token und Gruppen prüfen\nserverseitige Session erzeugen]
    Fail[Login ablehnen]

    Start --> Mode
    Mode -->|keycloak / kc| KC
    Mode -->|ldap| LDAP
    Mode -->|auto / hybrid / mixed| Fall
    Fall -->|ja| LDAP
    Fall -->|nein| KC
    LDAP -->|Prüfung erfolgreich| Session
    LDAP -->|Prüfung im expliziten LDAP-Modus fehlgeschlagen| Fail
    KC -->|Prüfung erfolgreich| Session
    KC -->|Prüfung fehlgeschlagen| Fail
```

| Modus      | Quelle der Identity-Claims                                   | Keycloak-Access-Token                                           | Fehlerverhalten                                               | Empfohlene Verwendung                                                                         |
| ---------- | ------------------------------------------------------------ | --------------------------------------------------------------- | ------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| `keycloak` | Keycloak-ID-Token; falls nicht vorhanden, Access-Token       | wird separat validiert; Gruppen werden daraus gelesen           | fail closed                                                   | direkte Keycloak-Benutzer oder Keycloak-User-Federation, wenn Keycloak-Claims maßgeblich sind |
| `ldap`     | Boundary-ID-Token vom Keycloak-Broker-Endpunkt               | wird separat validiert; Gruppen werden weiterhin daraus gelesen | fail closed bei Fehlern in Discovery, Tokenabruf oder Prüfung | verpflichtende Upstream-LDAP-/ADFS-Identitätssemantik                                         |
| `auto`     | zuerst Boundary-Identität, danach direkte Keycloak-Identität | wird in beiden Pfaden separat validiert                         | **Fallback auf Keycloak bei Boundary-Fehlern**                | Migrationen und kontrollierte Mischumgebungen                                                 |

> [!WARNING]
> `auto` ist bewusst verfügbarkeitsorientiert. Wenn ein LDAP-/ADFS-Boundary-Token eine Sicherheitsanforderung ist, muss der explizite Modus `ldap` verwendet werden; sonst kann eine nicht erreichbare oder fehlerhafte Boundary zu einer gültigen direkten Keycloak-Session führen.

### OIDC-/JWKS-Prüfung

Für jeden benötigten Provider führt `OidcVerifier` Folgendes aus:

1. Discovery-Dokument laden;
2. `issuer` und `jwks_uri` lesen;
3. JWKS laden;
4. nur RSA-Schlüssel akzeptieren, deren optionales `alg` `RS256` und deren optionales `use` `sig` ist;
5. aus RSA-`n` und `e` je JWK einen wiederverwendbaren `DecodingKey` erzeugen;
6. den öffentlichen Schlüssel nach `kid` speichern;
7. RS256 im JWT-Header sowie eine bekannte, nicht leere `kid` verlangen;
8. Signatur, Issuer, Audience, `exp` und `nbf` prüfen;
9. die Claims `exp`, `iss` und `aud` verlangen.

Schlüssel werden beim Login und erneut beim Refresh geladen. Zwischen diesen Ereignissen gibt es keinen eigenständigen periodischen JWKS-Refresh.

### Mapping von Benutzer- und Gruppen-Claims

`oiuserkeys` wird folgendermaßen interpretiert:

```text
user-id-claim;primary-username-claim;fallback-username-claim;given-name-claim;family-name-claim
```

Standardwerte sind `sub`, `unique_name`, `preferred_username`, `given_name` und `family_name`. Ist der primäre Benutzername leer, wird der Fallback verwendet.

`oiusergroupkeys` wird folgendermaßen interpretiert:

```text
group-claim;allowed-group-1;allowed-group-2;...
```

Der Claim darf ein JSON-Array oder ein mit Komma/Semikolon getrennter String sein. Gruppenvergleiche entfernen Leerzeichen und einen führenden Slash und vergleichen kleingeschrieben. Die Authentifizierung schlägt fehl, wenn keine konfigurierte erlaubte Gruppe vorhanden ist.

Nach erfolgreicher Token- und Gruppenprüfung erzeugt der Dienst ein Benutzerobjekt und ruft `processPersistUser` auf. Kann der Benutzer nicht persistiert werden, schlägt der Login fehl.

### Checkliste für den Keycloak-Client

Folgende Punkte vollständig konfigurieren und prüfen:

- der Realm aus `oirealm` existiert;
- die vertrauliche Client-ID entspricht `oiclientid`, das Client-Secret wird geschützt bereitgestellt;
- Authorization Code/Standard Flow ist aktiv;
- der exakte Wert von `oiredirectendpoint` ist als Redirect URI erlaubt;
- Frontend-Origins und Backend-`allowedOrigins` stimmen exakt überein;
- die Scopes `openid email profile` und alle benötigten Benutzer-Claims sind verfügbar;
- ein Gruppen-Mapper schreibt den konfigurierten Gruppen-Claim in das **Access-Token**;
- Audience-Mapper erzeugen die erwarteten ID-/Access-Token-Audiences oder die Audience-Umgebungsvariablen sind gesetzt;
- Keycloak Authorization Services, Ressourcen, Scopes und Policies sind für nicht-whitelistete Routen konfiguriert;
- Provider-Logout akzeptiert die konfigurierte Post-Logout-Redirect-URI;
- bei einem Broker stimmt der Identity-Provider-Alias mit `preferredidp` und dem Pfad in `oildaptokenendpoint` überein.

### Checkliste für LDAP-/ADFS-Boundary

- LDAP-Federation, ADFS oder externen Provider in Keycloak konfigurieren;
- ein OIDC-Discovery-Dokument mit Issuer und JWKS für das Boundary-Token bereitstellen;
- `oildapconfigurationendpoint` auf diese Discovery-URL setzen;
- sicherstellen, dass Keycloaks Broker-Token-Endpunkt ein `id_token` und ein nicht leeres `resource` liefert;
- sicherstellen, dass die `aud` des Boundary-Tokens dem zurückgegebenen `resource` entspricht;
- alle in `oiuserkeys` genannten Claims in das Boundary-Token aufnehmen;
- den Gruppen-Claim im Keycloak-Access-Token belassen, weil die Gruppenprüfung nicht das Boundary-Token verwendet;
- vertrauenswürdige Zertifikate nutzen und in Produktion `oiallowinsecuretls=false` setzen.

## Authentifizierungs-Sessions und Token-Refresh

### Session-Modell

Der Browser erhält lediglich eine opake, zufällige, URL-sichere 32-Byte-Session-ID im Cookie `sid_token`. Die Tokens verbleiben in einer In-Memory-`HashMap` des Backend-Prozesses:

- Identity-Token und Identitätsquelle;
- erwartete Identity-Token-Audience beziehungsweise Resource;
- Keycloak-Access-Token;
- optionales Keycloak-Refresh-Token;
- Ablaufzeiten von Access-/Refresh-Token;
- Ablaufzeit der serverseitigen Session.

Das initiale Cookie verwendet Pfad `/`, `SameSite=Lax`, die konfigurierten `Secure`-/`HttpOnly`-Flags, die konfigurierte Ablaufzeit sowie eine konfigurierte Domain, sofern diese nicht `localhost` ist.

> [!NOTE]
> Sessions gehen beim Prozessneustart verloren und werden nicht zwischen Replikaten geteilt. Ein Load-Balancer benötigt deshalb Sticky Sessions oder vorzugsweise einen im Backend implementierten gemeinsamen serverseitigen Session-Store.

### Prüfung geschützter Requests

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant G as AuthenticateToken-Guard
    participant S as In-Memory-Session-Store
    participant KC as Keycloak
    participant V as OIDC-Verifier

    C->>G: Request mit sid_token
    G->>S: Gespeicherten Tokenzustand auflösen
    alt Access-Token kurz vor Ablauf (60 Sekunden Skew)
        G->>KC: Refresh-Token-Grant
        KC-->>G: Neue Keycloak-Tokens
        G->>V: Discovery/JWKS neu laden und erneut validieren
        opt LDAP-Boundary-Session
            G->>KC: Neues Broker-/Boundary-Token abrufen
        end
        G->>S: Gespeicherten Tokenzustand ersetzen
    end
    G->>V: Identity-Token validieren
    G->>V: Keycloak-Access-Token validieren
    G->>KC: GET userinfo mit Access-Token
    KC-->>G: Erfolgreiche Userinfo-Response
    G->>G: Konfigurierte Gruppenzugehörigkeit erneut prüfen
    G-->>C: Request fortsetzen und Session-Cookie erneuern
```

Ein asynchrones Lock pro Session verhindert parallele Refreshes derselben Session. Jeder endgültige Validierungs- oder Refresh-Fehler meldet den Benutzer ab und entfernt den serverseitigen Tokenzustand.

Der `userinfo`-Aufruf muss für jeden geschützten Request erfolgreich sein, obwohl der Guard die Benutzerdaten primär aus dem validierten Identity-Token ableitet.

### Logout-Verhalten

| Route               | Tatsächliches Verhalten                                                                    |
| ------------------- | ------------------------------------------------------------------------------------------ |
| `GET /getLogoutUrl` | authentifizierte Route, die die konfigurierte Keycloak-End-Session-URL liefert             |
| `GET /getlogout`    | authentifizierte Route, die serverseitige Session und lokales Cookie zu entfernen versucht |
| `GET /logout`       | Root-Route, die lediglich zu `redirectafterlogin` weiterleitet                             |

Ein Frontend muss das Entfernen der lokalen Session und den Provider-Logout explizit koordinieren. Der Aufruf von `/logout` allein beendet weder sicher die Backend-Session noch die Keycloak-Session.

## Autorisierung mit Keycloak UMA

Die Authentifizierung stellt fest, wer der Benutzer ist. `AuthorizeToken` entscheidet anschließend, ob dieser authentifizierte Benutzer einen Domain-Endpunkt aufrufen darf.

```mermaid
flowchart TD
    Request[Authentifizierter Request]
    Path[Pfad und verschachtelte Query normalisieren]
    White{Pfad in WhiteList?}
    Group[Für jede Gruppe im Format MV/Untergruppe]
    Claims[Prozessbezogenes Claim-Token erzeugen]
    Scope[HTTP-Methode auf read/write/delete abbilden]
    UMA[UMA-Ticket-Entscheidung am Keycloak-Token-Endpunkt]
    Allow[Erlauben]
    Deny[403 Forbidden]

    Request --> Path --> White
    White -->|ja| Allow
    White -->|nein| Group
    Group --> Claims --> Scope --> UMA
    UMA -->|result=true| Allow
    UMA -->|false oder keine geeignete Gruppe| Deny
```

Scopes werden aus der HTTP-Methode abgeleitet: `GET` und sonstige Methoden ergeben `read`, `POST`/`PUT`/`PATCH` ergeben `write`, `DELETE` ergibt `delete`.

Nur normalisierte Gruppen im Format `MV/<Untergruppe>` nehmen an UMA-Ressourcenentscheidungen teil. Eine Gruppe wie `et-users` kann die Login-Allowlist erfüllen, erzeugt allein jedoch keine UMA-Ressourcenberechtigung.

### Aktuelle Autorisierungsklassifikation

Die mitgelieferten Vorlagen klassifizieren folgende Pfade als `WhiteList`:

```text
/version
/getlogouturl
/getlogout
/gettablerowcount
/getpatientlist
/getprocesslistbyid
/getprocessbyid
/getrecursiveformbyid
/getfieldextension
/persistlogfromui
/persistprocesstemplate
/persistprocessform
/persistrecursiveprocessform
/persistpatient
```

`/getformbyid` ist `ResourceTemplateBlackList`; `/getviewbyprocessidrowcount` und `/getviewbyprocessid` sind `ResourceProcessRelatedBlackList` und verwenden daher prozessbezogene UMA-Claims.

`WhiteList` bedeutet „UMA nach erfolgreicher Authentifizierung überspringen“, nicht „öffentlich“. Die meisten Handler verlangen weiterhin eine gültige Session über `AuthorizeToken`. Insbesondere alle whitelisteten Persistenz-Endpunkte müssen vor einem produktiven Einsatz geprüft werden.

## REST-API

### Basis-URL

Alle aktuellen Konfigurationsvorlagen verwenden `/` als `baseUrlExtension`:

```bash
ORIGIN='http://127.0.0.1:8081'
BASE_URL="$ORIGIN"
```

Wird `baseUrlExtension` geändert, muss es an `BASE_URL` angehängt werden. `/login`, `/redirect`, `/logout` und `/isAuthenticated` bleiben im Login-Modus am Server-Root gemountet.

### Verschachtelter `query`-Parameter

Viele Lese-Endpunkte erwarten einen äußeren Parameter namens `query`, dessen Wert selbst eine Query-Zeichenkette ist:

```text
?query=template=true&includeinactives=false
```

Der gesamte innere Wert muss gemeinsam kodiert werden:

```bash
curl --get "$BASE_URL/getProcessListById" \
  --data-urlencode 'query=template=true&includeinactives=false' \
  --cookie cookies.txt
```

Ohne Encoding kann ein Proxy oder Client das innere `&` als zweiten äußeren Parameter interpretieren.

### Allgemeine und Authentifizierungsrouten

| Methode | Pfad                           | Build-Modus | Beschreibung                                                             |
| ------- | ------------------------------ | ----------- | ------------------------------------------------------------------------ |
| `GET`   | `/version`                     | beide       | liefert Backend-Versionsinformationen                                    |
| `GET`   | `/getLoginUrl`                 | beide       | liefert konfigurierte Login-URL; im No-Login-Modus Redirect zum Frontend |
| `GET`   | `/login`                       | nur Login   | startet den Keycloak Authorization Code Flow                             |
| `GET`   | `/redirect?code=...&state=...` | nur Login   | Callback, State-Prüfung, Token Exchange und Session-Erzeugung            |
| `GET`   | `/isAuthenticated`             | nur Login   | validiert die aktuelle Session                                           |
| `GET`   | `/getLogoutUrl`                | nur Login   | liefert Provider-Logout-URL                                              |
| `GET`   | `/getlogout`                   | nur Login   | entfernt Backend-Session/Cookie                                          |
| `GET`   | `/logout`                      | nur Login   | leitet lediglich zu `redirectafterlogin` weiter                          |

### Lese-Routen

Die Pfade werden an `BASE_URL` angehängt.

| Methode | Pfad                          | Innerer `query`-Wert                                                                           |
| ------- | ----------------------------- | ---------------------------------------------------------------------------------------------- |
| `GET`   | `/getTableRowCount`           | `table=patients[&filter=<Base64 JSON>]`                                                        |
| `GET`   | `/getPatientList`             | `table=patients[&filter=<Base64 JSON>]`                                                        |
| `GET`   | `/getProcessListById`         | Templates: `template=true[&includeinactives=false]`; Patient: `template=false&pid=<patientId>` |
| `GET`   | `/getProcessById`             | `template=<bool>&pid=<processId-or-processValueId>[&includeinactives=false]`                   |
| `GET`   | `/getFormById`                | `template=<bool>&pid=<processId-or-processValueId>&fid=<formId>[&includeinactives=false]`      |
| `GET`   | `/getRecursiveFormById`       | `pid=<processValueId>&fid=<formId>&pfvid=<parentFormValueId>[&cfvid=<childFormValueId>]`       |
| `GET`   | `/getFieldExtension`          | `formid=<formId>&fieldid=<fieldId>&optionnames=<names>[&formvalueid=<formValueId>]`            |
| `GET`   | `/getViewByProcessIdRowCount` | `table=patients&pid=<processId>[&filter=<Base64 JSON>]`                                        |
| `GET`   | `/getViewByProcessId`         | `table=patients&pid=<processId>[&filter=<Base64 JSON>]`                                        |

Der aktuelle Tabellenvalidator akzeptiert für tabellenbasierte Operationen `patients`.

Beispiele:

```bash
curl --get "$BASE_URL/getPatientList" \
  --data-urlencode 'query=table=patients' \
  --cookie cookies.txt
```

```bash
curl --get "$BASE_URL/getFormById" \
  --data-urlencode 'query=template=false&pid=PROCESS_VALUE_ID&fid=FORM_ID' \
  --cookie cookies.txt
```

### Persistenz-Routen

| Methode | Pfad                           | Body                                               |
| ------- | ------------------------------ | -------------------------------------------------- |
| `POST`  | `/persistLogFromUi`            | `LogFromUx`-Objekt                                 |
| `POST`  | `/persistProcessTemplate`      | vom Domain-Plugin erwartetes Prozess-Template-JSON |
| `POST`  | `/persistProcessForm`          | `WrapupProcess`                                    |
| `POST`  | `/persistRecursiveProcessForm` | `WrapupRecursiveProcess`                           |
| `POST`  | `/persistPatient`              | `WrapupPatient`                                    |

Minimaler Prozessformular-Wrapper:

```json
{
  "is_new": false,
  "process_value_id": "PROCESS_VALUE_ID",
  "patient_id": "PATIENT_ID",
  "process_id": "PROCESS_ID",
  "process_form": {
    "...": "vollständiges Form-Objekt"
  }
}
```

Minimaler Patienten-Wrapper:

```json
{
  "is_new": true,
  "patient_core": {
    "...": "vollständiges PatientCore-Objekt"
  }
}
```

### Genetische Varianten-Routen

Diese Routen werden durch [`VariantFilter`](Plugins/VariantFilter/README_DE.md) implementiert:

| Methode | Pfad           | Body                                 | Zweck                                                                                                         |
| ------- | -------------- | ------------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| `POST`  | `/loadSnvData` | `{ "patient_ids": ["<uuid>", ...] }` | SNV-Daten laden, validieren, normalisieren und eine Cache-Generation für die aktuelle Session veröffentlichen |
| `GET`   | `/getSnvCache` | keiner                               | diagnostischen SNV-Cache der aktuellen Session liefern                                                        |

Für einen erfolgreichen Dispatch müssen sowohl `LoadSnvData -> VariantFilter` als auch `GetSnvCache -> VariantFilter` in `function_modules` der aktiven Konfiguration stehen. Diese Mappings existieren in den eingecheckten Dev-, Prod- und Test-Templates, nicht jedoch in der generischen, der Swagger-Dev- oder der aktuell gestagten Konfiguration.

> [!WARNING]
> Im aktuellen Login-Quellpfad greifen beide Routen auf `authorized.user.session_key` zu, obwohl `AuthenticateToken` kein Feld `session_key` definiert. Dieser Vertragsbruch muss behoben werden, bevor die authentifizierten SNV-Routen als build-fertig gelten können. Der No-Login-Pfad leitet separat einen lokalen Cache-Schlüssel ab. Details zu Cache- und Veröffentlichungssemantik stehen in der [VariantFilter-README](Plugins/VariantFilter/README_DE.md#rest-routen).

### Swagger und CORS

Mit dem Feature `swagger` ergeben sich beim aktuellen Root-Prefix:

```text
http://127.0.0.1:8081/docs
http://127.0.0.1:8081/openapi.json
```

Jede Leseoperation besitzt zusätzlich eine `Test`-Redirect-Route, damit verschachtelte Query-Eingaben in Swagger einfacher verwendbar sind.

CORS vergleicht exakt gegen `allowedOrigins`, aktiviert Credentials, erlaubt die Header `content-type` und `x-api-key` und meldet `POST, GET, PATCH, OPTIONS`. Ein nicht erlaubter Preflight erhält `403`.

## Administrative CLI

Operative Kommandos sind durch die Kenntnis des effektiv von Rocket verwendeten `secret_key` geschützt. Die Autorisierung erfolgt, bevor Konfiguration, Plugins oder Datenbankoperationen initialisiert werden.

### Empfohlener Wrapper

```bash
./02-ezf-backend.sh init
./02-ezf-backend.sh status
./02-ezf-backend.sh connect
./02-ezf-backend.sh sysuser
./02-ezf-backend.sh import patient.json process.json
./02-ezf-backend.sh import --dir ./import-data
./02-ezf-backend.sh import --template process-template.json
./02-ezf-backend.sh export ./export
./02-ezf-backend.sh export --template ./export
./02-ezf-backend.sh server
```

Das Secret-Verzeichnis wird mit Modus `700`, die Datei mit `600` angelegt. Der Wrapper lehnt symbolische Secret-Links ab und gibt den Schlüssel niemals aus.

### Direkte Binäroptionen

```text
-u, --sysuser
-c, --connect
-i, --import <directory-or-comma-separated-files>
-e, --export <directory>
-d, --dir
-t, --template
--secret-key-file <file>
--secret-key-stdin
```

Priorität der Credential-Quellen:

1. `--secret-key-file`
2. `--secret-key-stdin`
3. `EZFBACKEND_CLI_SECRET_KEY_FILE`
4. `EZFBACKEND_CLI_SECRET_KEY`

Das Secret selbst darf nicht als Kommandozeilenargument übergeben werden. Der erwartete Schlüssel wird über Rockets normale Konfigurationskette einschließlich `ROCKET_SECRET_KEY` geladen.

### Exit-Codes

| Code | Bedeutung                               |
| ---: | --------------------------------------- |
|  `0` | Erfolg                                  |
|  `1` | Systemuser-Operation fehlgeschlagen     |
|  `2` | Import fehlgeschlagen                   |
|  `3` | Export fehlgeschlagen                   |
|  `4` | Datenbankverbindungstest fehlgeschlagen |
|  `5` | Startup-Vorbereitung fehlgeschlagen     |
|  `6` | API-Start fehlgeschlagen                |
|  `7` | CLI-Secret-Autorisierung fehlgeschlagen |
|  `8` | ungültige CLI-Optionskombination        |

Das CLI-Secret ist nur dann eine wirksame Grenze, wenn nicht vertrauenswürdige Aufrufer weder Rockets erwartete Konfiguration noch das gelieferte Credential gleichzeitig ersetzen können. `ROCKET_CONFIG`, Prozessumgebung, Binärdatei und Secret-Datei müssen durch Betriebssystemrechte geschützt werden.

## Build und Deployment

### Build-Pipeline

```mermaid
flowchart TD
    Env[EZFBACKEND_*-Variablen]
    Run[run_make.sh / run_make_dev.sh]
    Edit[set_enviro.sh\nverändert Cargo-Manifeste]
    Secret[02-ezf-backend.sh init]
    Cargo[cargo build]
    Target[target/debug oder target/release]
    Stage[make.sh kopiert Konfiguration\nund verschiebt Plugin-Bibliotheken]
    Deploy[deployment/debug oder release]
    Runtime[BackendSrv-Laufzeit]

    Env --> Run
    Run --> Edit
    Run --> Secret
    Edit --> Cargo
    Cargo --> Target
    Target --> Stage
    Stage --> Deploy
    Deploy --> Runtime
```

### Wichtiges Verhalten der Skripte

- `run_make.sh` baut nur Release, erzwingt `login_required` und löscht anschließend Teile von `target/release`.
- `run_make_dev.sh` baut Debug und Release und berücksichtigt `EZFBACKEND_LOGIN_REQUIRED=0`.
- `set_enviro.sh` verändert alle passenden `Cargo*.toml`, setzt Versionen/Features und erzeugt `.bak`-Dateien.
- `make.sh` entscheidet anhand der Argumentanzahl über Debug/Release, nicht anhand geparster Cargo-Optionen.
- `make.sh` **verschiebt** Plugin-Bibliotheken aus `target`; spätere Schritte können deshalb einen erneuten Build benötigen.
- Das Staging setzt vorhandene `database.ini`-Dateien voraus, obwohl diese nicht committed werden dürfen.
- Die aktuellen Skripte nutzen kein `cargo --locked`; die Dockerfiles führen zusätzlich `cargo update` aus.

Ein Compiler-Check ohne Plugin-Staging:

```bash
cargo check --workspace --all-targets
cargo test --workspace --no-run
```

Ein normaler Cargo-Build erzeugt nicht automatisch die vollständige Laufzeit-Plugin-Struktur.

### Feature-Auswahl

`BackendSrv` selbst definiert keine Features namens `swagger`, `login_required` oder Docker-Features. Die Auswahl befindet sich in den Dependency-Manifesten:

- Standardfeature von `UserApi`: `login_required` oder `no_login_required`;
- Feature der Abhängigkeit `BackendSrv -> UserApi`: `swagger` oder `noswagger`;
- Features der `Common`-Abhängigkeiten: `docker`/`without_docker` und Datenbankfeatures.

`cargo build -p BackendSrv --features swagger,login_required` ist für das aktuelle Manifest daher ungültig.

## Plugin-System

EZF-Backend trennt Domain-Orchestrierung und Datenbankzugriff über dynamisch geladene Rust-Bibliotheken. Plugin-spezifische Details stehen nun direkt beim jeweiligen Plugin, statt in dieser Hauptdokumentation dupliziert zu werden.

### Plugin-Dokumentation

| Plugin           | Typ                   | Aktuelle Rolle und Aktivierung                                                                                                  | Dokumentation                                                                                      |
| ---------------- | --------------------- | ------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `ProcessTracker` | Domain/Orchestrierung | primärer Router für Prozess, Formular, View, Persistenz, Import und Export; in allen eingecheckten Hauptkonfigurationen gemappt | [Deutsch](Plugins/ProcessTracker/README_DE.md) · [English](Plugins/ProcessTracker/README.md)       |
| `VariantFilter`  | Domain/Cache          | SNV-Laden und Session-bezogener Cache; nur in Dev-/Prod-/Test-Templates gemappt                                                 | [Deutsch](Plugins/VariantFilter/README_DE.md) · [English](Plugins/VariantFilter/README.md)         |
| `Panels`         | Domain                | gebaut und gestaged, aber nicht gemappt; regulärer Dispatch benötigt zuerst eine `buildProtocol()`-Implementierung              | [Deutsch](Plugins/Panels/README_DE.md) · [English](Plugins/Panels/README.md)                       |
| `MolgenDB`       | Datenbank             | Microsoft-SQL-Server-Implementierung für ProcessTracker und VariantFilter                                                       | [Deutsch](Plugins/Database/MolgenDB/README_DE.md) · [English](Plugins/Database/MolgenDB/README.md) |
| `Onkostar`       | Datenbank             | MySQL-Patienten-Identifier-Quelle; gebaut/gestaged, aber von aktuellen ProcessTracker-Buildern nicht ausgewählt                 | [Deutsch](Plugins/Database/Onkostar/README_DE.md) · [English](Plugins/Database/Onkostar/README.md) |

### Gemeinsamer Lade- und Dispatch-Vertrag

Der Loader durchsucht die konfigurierten Plugin-Verzeichnisse nach der plattformspezifischen Dynamic-Library-Erweiterung, löst das exportierte Symbol `Instantiate` auf, übernimmt ein boxed `IPlugin` und ruft `on_load()` auf. Eine reguläre Domain-Anfrage folgt anschließend diesem Vertrag:

1. `function_modules` ordnet den konfigurierten Funktionsnamen einem Domain-Plugin zu;
2. der Host ruft `buildProtocol(function, params)` auf;
3. `domainSetup(path, protocol)` erzeugt oder wählt die Operation;
4. `IDomain::apply(user)` führt sie aus;
5. ein Domain-Plugin kann ein Datenbank-Plugin auflösen und ein Datenbankprotokoll delegieren.

Eine Bibliothek auf dem Dateisystem aktiviert ihre Funktionen noch nicht. Sie muss gestaged sein, erfolgreich laden und über das aktive Mapping ausgewählt werden. Datenbank-Plugins benötigen zusätzlich eigene Konfigurations- und Secret-Dateien im erwarteten Laufzeitverzeichnis.

### Plugin ergänzen

1. Workspace-Crate mit `[lib] crate-type = ["cdylib"]` ergänzen, optional zusätzlich `"rlib"` für direkte Tests;
2. `IPlugin` und die benötigten Domain-/Datenbank-Schnittstellen implementieren;
3. `Instantiate` mit dem Projektmakro exportieren;
4. Bibliothek und Laufzeitdateien in die Staging-Skripte aufnehmen;
5. Domain-Funktionen in `function_modules` der ausgewählten Konfiguration mappen;
6. das Plugin in eigener `README.md` und `README_DE.md` dokumentieren und in der Tabelle oben verlinken;
7. Host und Plugins mit kompatibler Toolchain und Dependency-Auflösung bauen;
8. Laden, Dispatch, Fehler, Nebenläufigkeit sowie Debug-/Release-Strukturen testen.

> [!WARNING]
> Die aktuelle Methode `PluginManager::load_plugin` hält den `libloading::Library`-Handle nach Rückgabe des Plugin-Objekts nicht fest. Das Verwerfen des Handles kann Code entladen, auf den das Rust-Trait-Objekt weiterhin verweist. Der Loader muss die `Library` mindestens so lange wie das Plugin halten, bevor dynamisches Laden/Entladen als produktionssicher gilt. Rust-Trait-Objekte besitzen zudem keine stabile compilerübergreifende ABI. Plugin-spezifische Nebenläufigkeits- und Implementierungsrisiken sind in den verlinkten READMEs beschrieben.

## Docker, CI und Reverse Proxy

### Aktuelle Dockerfiles

`Docker/dockerfile_dev`, `dockerfile_test` und `dockerfile_prod`:

- verwenden `rust:latest` statt einer gepinnten Toolchain;
- installieren Buildwerkzeuge und Datenbankabhängigkeiten in das finale Image;
- kopieren das vollständige Projekt und führen `cargo update` aus;
- bauen über den mutierenden Shell-Workflow;
- enden mit `tail -f /dev/null`, statt BackendSrv zu starten;
- laufen als standardmäßig privilegierter Image-Benutzer.

Es handelt sich um Entwicklungs-/Build-Images, nicht um produktionsreife Runtime-Images. Erforderlich sind ein gepinnter Multi-Stage-Build, ein minimales Runtime-Image, ein unprivilegierter Benutzer, zur Laufzeit gemountete Konfiguration/Secrets, Healthcheck und ein echter `BackendSrv`-Entrypoint.

Die aktuelle `.dockerignore` enthält `*.ini.*`; dadurch wird eine einfache Datei `database.ini` nicht zuverlässig ausgeschlossen. Den Build-Kontext explizit prüfen.

### GitHub Actions

Die vorhandenen Development- und Production-Workflows sind manuell gestartete `workflow_dispatch`-Image-Builds mit Push nach GHCR. Formatierung, Compiler-Checks, Clippy, Unit-Tests, Secret-Scanning und Image-Vulnerability-Checks sind derzeit nicht enthalten.

### Reverse Proxy

Die mitgelieferte `Caddyfile` proxyt ausschließlich `POST /redirect`, während der implementierte OIDC-Callback `GET /redirect` verwendet. Vor Nutzung muss der Matcher korrigiert werden. Ein konzeptionelles Minimalbeispiel:

```caddyfile
backend.example.org {
    reverse_proxy /redirect 127.0.0.1:8081
    reverse_proxy 127.0.0.1:8081
}
```

Zusätzlich korrekte Client-/Proto-Header weiterreichen, den öffentlichen Host erhalten und `oiredirectendpoint`, Cookie-Domain, Keycloak-Redirect-URIs sowie Frontend-URLs exakt aufeinander abstimmen.

## Tests

Empfohlene lokale Prüfungen:

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p VariantFilter
cargo test -p MolgenDB
bash -n 00-load_data.sh 01-deploy.sh 02-ezf-backend.sh \
  run_make.sh run_make_dev.sh set_enviro.sh make.sh
```

Integrationstests sollten getrennt abdecken:

- direkten Keycloak-Login mit gültiger/ungültiger Signatur, Issuer, Audience, Ablaufzeit und Gruppen-Claims;
- LDAP-/ADFS-Boundary-Login sowie explizite Fehler bei Discovery, Broker-Token-Abruf, Signatur und Audience;
- das Fallback-Verhalten von `auto`;
- State-Cookie-Mismatch und Ablauf;
- Token-Refresh und ungültig gewordene Keycloak-Sessions;
- lokalen und Provider-Logout;
- UMA-Allow/Deny für jede Ressource und jeden Scope;
- Datenbankverbindung, Import/Export und alle Persistenzrouten;
- Plugin-Laden auf jeder unterstützten Plattform sowie Funktionen, Cache- und Datenbankverhalten aus den jeweiligen Plugin-READMEs;
- VariantFilter-Mapping, Session-Isolation, Cache-Invalidierung und Integration der Login-/No-Login-Routen;
- CORS- und Reverse-Proxy-Verhalten mit den echten öffentlichen URLs.

Tests mit realen Datenbanken oder Identity Providern müssen disposable Umgebungen und Nicht-Produktions-Zugangsdaten verwenden.

## Sicherheit und bekannte Einschränkungen

### Sofortmaßnahmen

1. Rocket-, OIDC-, Datenbank-, Registry- und sonstige Zugangsdaten aus Archiv oder Git-Historie rotieren;
2. `.secrets`, `database.ini`, Registry-Login-Dateien, Logs, Dumps und erzeugte Deployment-Dateien aus Commits und Build-Kontexten entfernen;
3. Git-Historie bei committed Secrets bereinigen, wobei Rotation trotzdem zwingend bleibt;
4. geschützte Laufzeit-Secret-Injektion und Least-Privilege-Dateirechte einrichten;
5. die Autorisierungs-Whitelist prüfen, insbesondere jeden Persistenz-Endpunkt.

### Härtung der Authentifizierung

- PKCE (`S256`) zum Authorization Code Flow hinzufügen;
- eine OIDC-`nonce` erzeugen und im ID-Token validieren;
- unbekannte `oiidentitysource`-Werte künftig strikt ablehnen;
- `auto` vermeiden, wenn Boundary-Identität verpflichtend ist;
- begrenzten JWKS-Refresh/Retry implementieren, wenn ein Provider zwischen Login und Refresh auf eine unbekannte `kid` rotiert;
- für mehrere Replikate und Neustarts einen gemeinsamen verschlüsselten Session-Store einsetzen;
- die Abhängigkeit von Keycloak-`userinfo` bei jedem Request reduzieren, falls lokale JWT-Prüfung für die gewünschte Policy genügt;
- sicherstellen, dass Cookie-Erneuerung dieselben Domain-Regeln wie die initiale Session-Erzeugung verwendet;
- das lokale Löschen von Host-only- und Domain-Cookies beim Logout prüfen;
- `oiallowinsecuretls` niemals in Produktion aktivieren.

### Härtung von Build und Laufzeit

- mutierende Manifestbearbeitung durch explizites Cargo-Feature-Forwarding ersetzen;
- Rust-Toolchain und Abhängigkeiten pinnen und mit gepflegter Lockdatei bauen;
- `cargo update` aus Image-Builds entfernen;
- Dynamic-Library-Handles festhalten und eine sicherere Plugin-ABI definieren;
- den re-entranten ProcessTracker-zu-MolgenDB-Lock-Pfad im Plugin-Manager entfernen;
- den Vertragsbruch zwischen authentifizierten SNV-Routen und `AuthenticateToken.session_key` beheben sowie die VariantFilter-Paketversion angleichen;
- Docker-`tail -f /dev/null` durch einen unprivilegierten Anwendungs-Entrypoint ersetzen;
- Compiler-, Test- und Security-Checks in Pull Requests ergänzen;
- fest eingetragene Container-Namen und Deployment-Pfade parametrieren;
- jede Konfigurationsdatei vor Startup validieren und feldspezifische Fehlermeldungen liefern.

## Fehlerbehebung

### `Preparing failed: correct main configuration is missing`

Prüfen:

```bash
export EZFBACKEND_HOME=/absoluter/pfad/EZF-Backend
ls -l "$EZFBACKEND_HOME/deployment/config.json"
python3 -m json.tool "$EZFBACKEND_HOME/deployment/config.json" >/dev/null
```

Der initiale Pfad ist fest `deployment/config.json` unterhalb von `EZFBACKEND_HOME`.

### Login-Schleife oder `/redirect` schlägt fehl

Folgende Werte exakt abgleichen:

- öffentliches Schema, Host und Pfad in `oiredirectendpoint`;
- erlaubte Redirect URI in Keycloak;
- Reverse-Proxy-Routing für **GET** `/redirect`;
- `domain`, `secureCookie` und HTTPS-Verhalten;
- CORS-Origin, wobei normale Browser-Redirects selbst keine CORS-Anfragen sind;
- Verfügbarkeit des privaten Rocket-`secret_key`;
- Pfad und zehnminütige Lebenszeit des State-Cookies;
- Systemuhren von Backend, Keycloak und Upstream-Provider.

### `InvalidAudience`, `InvalidIssuer` oder unbekannte `kid`

- `iss`, `aud` und `kid` des Tokens untersuchen, ohne das vollständige Token zu loggen;
- `iss` mit dem Discovery-Dokument vergleichen, nicht nur mit der konfigurierten Basis-URL;
- Keycloak-Audience-Mapper oder die dokumentierten Audience-Override-Variablen konfigurieren;
- im Boundary-Modus sicherstellen, dass `resource` der Token-Audience entspricht;
- prüfen, ob JWKS einen RS256-Signaturschlüssel mit der Token-`kid` enthält;
- nach Key-Rotation einen neuen Login beziehungsweise Refresh auslösen.

### LDAP-Modus schlägt fehl, obwohl der Keycloak-Login erfolgreich wirkt

Browser-Authentifizierung bei Keycloak und Identitätsannahme durch das Backend sind getrennte Schritte. Broker-Alias, `preferredidp`, `oildaptokenendpoint`, Boundary-Discovery-URL, TLS-Trust, zurückgegebenes `id_token`, `resource`-Audience und Claims prüfen. Im Modus `auto` die Warnlogs kontrollieren, weil das Backend möglicherweise auf direkte Keycloak-Identität zurückgefallen ist.

### Benutzer ist authentifiziert, erhält aber `403`

Zunächst Gruppenablehnung und UMA-Ablehnung unterscheiden:

- das Keycloak-**Access-Token** muss mindestens eine erlaubte Gruppe aus `oiusergroupkeys` enthalten;
- nicht-whitelistete Autorisierung benötigt eine Gruppe `MV/<Untergruppe>`;
- Ressource, Prozess-ID, Claim-Name, Scope, Keycloak-Ressourcen-URI, Policy und Permission müssen zusammenpassen;
- verschachtelte Query-Werte müssen URL-kodiert sein, damit der Guard `template` und `pid` findet.

### Session verschwindet nach Neustart oder auf einem anderen Replikat

Das ist beim aktuellen In-Memory-Session-Store erwartetes Verhalten. Einen einzelnen Prozess mit Sticky Routing betreiben oder einen gemeinsamen Session-Backend implementieren.

### `02-ezf-backend.sh status` zeigt Cargo, aber `server` tut nichts

Die Statusfunktion kündigt einen Cargo-Fallback an, `run_backend` endet jedoch nach der Prüfung ausführbarer Pfade. `target/release/BackendSrv` bauen, `EZFBACKEND_BINARY` setzen oder das Skript so korrigieren, dass es Cargo ausführt und bei fehlender Binärdatei explizit fehlschlägt.

### Plugin-Load crasht oder verhält sich unvorhersehbar

Zunächst Bibliotheksstruktur und Dateierweiterung prüfen. Danach den Lifetime-Fehler des Loaders beheben: Der `libloading::Library`-Handle muss während der gesamten Lebenszeit des Plugin-Objekts erhalten bleiben. Host und Plugins gemeinsam mit derselben Toolchain neu bauen.

### Docker-Container bleibt aktiv, aber Port 8081 antwortet nicht

Das aktuelle Image-Kommando lautet `tail -f /dev/null`; es startet den Dienst nicht. Die Binärdatei explizit ausführen oder den Dockerfile-Entrypoint ersetzen.

## Lizenz

Die Workspace-Crate-Metadaten deklarieren `MIT OR Apache-2.0`. Vor einer Distribution müssen die zugehörigen Lizenztexte und alle Verpflichtungen der eingebetteten Drittanbieterkomponenten enthalten sein.

Als Autoren sind in den Crate-Metadaten unter anderem Anselm Hoppmann, Georg Kohnke, Frederik Voigt und Jonas Gassenschmidt aufgeführt.
