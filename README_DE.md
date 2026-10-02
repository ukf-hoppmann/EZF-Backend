# EZF-Backend

[English documentation](README.md) · [REST-API-Architektur](docs/REST_API_ARCHITECTURE_DE.md)

`EZF-Backend` ist ein modulares Rust-Backend für Patienten-, Prozess-, Formular- und View-Daten. Es kombiniert eine Rocket-REST-API, OIDC-Login über Keycloak, eine optionale Identitätsableitung aus einem von Keycloak vermittelten LDAP-/ADFS-Boundary-Token, serverseitige Sessions, Keycloak-UMA-Autorisierung, administrative Import-/Export-Kommandos sowie dynamisch geladene Domain- und Datenbank-Plugins.

Diese Dokumentation beschreibt den hochgeladenen Projektstand mit Workspace-Version **3.2.1** und Rust-Edition **2024**.

> [!CAUTION]
> **Das hochgeladene Archiv darf nicht unverändert deployed werden.** Es enthält umgebungsspezifische Konfigurationen, eine erzeugte Rocket-Secret-Datei, Datenbankkonfigurationen, Hilfsdateien für Registry-Zugriffe, Logdateien und Git-Metadaten. Alle Zugangsdaten, die jemals im Archiv oder in dessen Historie gespeichert waren, müssen als offengelegt behandelt werden: widerrufen beziehungsweise rotieren, aus Repository und Image-Build-Kontext entfernen und über einen geschützten Laufzeit-Secret-Mechanismus bereitstellen.

## Inhalt

- [Überblick](#überblick)
- [Architektur](#architektur)
- [Detaillierte Architektur der statischen und dynamischen REST-API](docs/REST_API_ARCHITECTURE_DE.md)
- [Domänenneutrale Datenbank-Plugin-Architektur](docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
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
- JSON-Import/-Export und Datenbankverbindungstest über die Kommandozeile
- dynamisch geladene Plugins, die Funktionszuständigkeit, REST-Endpunkte und OpenAPI-Metadaten exportieren
- Komponenten für Microsoft SQL Server, MySQL/MariaDB, ODBC und ein eingebettetes ORM

### Geprüfter Projektstand

| Eigenschaft                          | Aktueller Wert                    |
| ------------------------------------ | --------------------------------- |
| Workspace-Version                    | `3.2.1`                           |
| Rust-Edition                         | `2024`                            |
| Ausführbares Crate                   | `BackendSrv`                      |
| HTTP-Framework                       | Rocket `0.5.1`                    |
| Standard-Listener                    | `0.0.0.0:8081`                    |
| Aktuelle `baseUrlExtension`-Vorlagen | `/`                               |
| Standard-Login-Feature               | `login_required`                  |
| API-Feature in `BackendSrv`          | `swagger`                         |
| Primäres Datenbankprofil             | `db_mssql`                        |
| API-exportierende Domain-Plugins     | `ProcessTracker`, `VariantFilter` |
| Pluginvertrag / Konstruktor          | logischer Vertrag `6` / ABI `2` / `InstantiateV2`     |
| Name des Session-Cookies             | `sid_token`                       |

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
        UserApi[UserApi\nRocket und Sicherheitsgrenze]
        Static[StaticApi\nLogin, Session, Patienten-Stammdaten]
        Dynamic[DynamicApi / PluginRouteFactory\nManifest zu Rocket und OpenAPI]
        Auth[OIDC-Authentifizierung\nSessions und UMA-Autorisierung]
        OpenAPI[Gemeinsames OpenAPI\nund Swagger UI]
        PH[PluginHost\nPluginManager / Bibliotheks-Lifecycle]
        Catalog[PluginCatalog\nFunktionen und Endpunkte]
        UC[UseCases\nPatientManager / Application Ports]
        DBC[DatabaseContracts\ndomänenneutrale DB-Requests]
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
        PT[ProcessTracker\nProzess-REST-API]
        VF[VariantFilter\nSNV-REST-API]
        Panels[Panels\nkein öffentlicher Endpunkt]
        SnvCache[(Session-bezogener\nSNV-Cache)]
    end

    subgraph DatabasePlugins[Datenbank-Plugins]
        Molgen[MolgenDB\nMS SQL Server]
        Onkostar[Onkostar\nMySQL]
    end

    MSSQL[(Microsoft SQL Server)]
    MYSQL[(MySQL / MariaDB)]

    Browser --> UserApi
    Client --> UserApi
    Operator --> Entry
    Entry --> PH
    Entry --> UserApi
    PH --> Catalog
    PH --> PT
    PH --> VF
    PH --> Panels
    UserApi --> Static
    UserApi --> Dynamic
    UserApi --> Auth
    UserApi --> OpenAPI
    Catalog --> Dynamic
    Auth <--> KC
    KC <--> External
    Auth --> JWKS
    Static --> UC
    Dynamic --> PT
    Dynamic --> VF
    PT --> Molgen
    PT --> DBC
    VF --> DBC --> Molgen
    VF --> SnvCache
    PH -. verfügbares Datenquellen-Plugin .-> Onkostar
    Molgen --> MSSQL
    Onkostar --> MYSQL
    UC --> Infra
    Infra --> Model
    Shared --> UserApi
    Shared --> UC
    Shared --> Infra
```

### Zuständigkeiten im Workspace

| Crate oder Verzeichnis                                                | Zuständigkeit                                                                                                                         |
| --------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `BackendSrv`                                                          | ausführbarer Einstiegspunkt, CLI-Autorisierung, Konfiguration, Plugin-Bootstrap, Import/Export, Verbindungstest und API-Start         |
| `UserApi/src/RestApi/StaticApi`                                       | zur Compilezeit definierte Rocket-Handler für Login, Logout, Sessions, Version, UI-Logging und Patienten-Stammdaten                   |
| `UserApi/src/RestApi/DynamicApi`                                      | generischer authentifizierter Plugin-Handler, dynamische Rocket-Routen, Response-Härtung und Plugin-OpenAPI-Operationen               |
| `UserApi/src/ApiHelper/ApiStartUp.rs`                                 | Plugins vorladen, Katalog übernehmen, statische und dynamische Routen/OpenAPI zusammenführen, Swagger/CORS mounten und Rocket starten |
| `UseCases`                                                            | Fachliche Application-Services und Ports, insbesondere `PatientManager`                                                           |
| `PluginContracts`                                                    | Rust-seitige Plugin-SDK-Verträge (`IPlugin`, `ApiContract`) ohne Loader-/Host-Runtime                                                |
| `PluginHost`                                                         | Dynamic-Library-Loader, Plugin-Lifecycle, Registry, Catalog und Host-Capabilities                                                   |
| [`DatabaseContracts`](docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)        | domänenneutrale Werte, Parameter, Query-/Execute-Requests, Resultsets, Ausführungsergebnisse und Datenbankfehler                        |
| `Infrastructure`                                                      | Laden der Hauptkonfiguration, Erzeugung von Datenquellen und konkrete Operationsverdrahtung                                           |
| `Entities`                                                            | Domain-Modelle, DTOs, Repository-Objekte, Konfigurationsschema, Persistenz-Wrapper und Fehler                                         |
| `Common`                                                              | Logging, HTTP-Helfer, Pfade, Datenbankabstraktionen und ODBC-/MSSQL-/MySQL-Unterstützung                                              |
| [`Plugins/ProcessTracker`](Plugins/ProcessTracker/README_DE.md)       | besitzt die dynamischen Prozess-, Formular-, Field-Extension-, View- und Prozess-Persistenz-Endpunkte                                 |
| [`Plugins/VariantFilter`](Plugins/VariantFilter/README_DE.md)         | besitzt `/loadSnvData`, `/getSnvCache` und `/filterSnvData` sowie SNV- und Filterergebnis-Cache                                      |
| [`Plugins/Panels`](Plugins/Panels/README_DE.md)                       | Domain-Plugin mit Manifest, derzeit jedoch ohne öffentlichen REST-Endpunkt                                                            |
| [`Plugins/Database/MolgenDB`](Plugins/Database/MolgenDB/README_DE.md) | Microsoft-SQL-Server-Datenquellen-Plugin für Domain-Plugins                                                                           |
| [`Plugins/Database/Onkostar`](Plugins/Database/Onkostar/README_DE.md) | MySQL-Patienten-Identifier-Datenquellen-Plugin ohne öffentlichen REST-Endpunkt                                                        |

Die Plugin-Verzeichnisse enthalten fünf Plugin-Crates. `ProcessTracker`, `VariantFilter`, `Panels`, `MolgenDB` und `Onkostar` sind Workspace-Member und werden durch den aktuellen Build-Ablauf gestaged. Laufzeit-Endpunkte und Funktionszuständigkeiten stammen aus erfolgreich geladenen Pluginmanifesten und nicht aus dem historischen JSON-Feld `function_modules`.

### Statische und dynamische REST-API

Die API trennt Plattform-HTTP-Aufgaben bewusst von Plugin-eigener Fachfunktionalität:

| Routenkategorie                   | Eigentümer                    | Beispiele                                                                      | Registrierung                                      |
| --------------------------------- | ----------------------------- | ------------------------------------------------------------------------------ | -------------------------------------------------- |
| Statische Plattform und Identität | `StaticApi`                   | `/login`, `/redirect`, `/logout`, `/isAuthenticated`, `/version`               | Rocket-Routen zur Compilezeit                      |
| Statische Patienten-Stammdaten    | `StaticApi`                   | `/getTableRowCount`, `/getPatientList`, `/persistPatient`, `/persistLogFromUi` | `openapi_get_routes_spec!`                         |
| Dynamische Fach-API               | Pluginmanifest + `DynamicApi` | ProcessTracker- und VariantFilter-Endpunkte                                    | `PluginCatalog` → `PluginRouteFactory`             |
| Datenquellen-Plugins              | Datenbank-Plugin              | MolgenDB und Onkostar                                                          | interne Domain-Delegation; keine öffentliche Route |

`UserApi` bleibt die alleinige HTTP- und Sicherheitsgrenze. Es authentifiziert und autorisiert den Request, erzwingt Body- und Content-Type-Grenzen, erzeugt einen bereinigten `PluginPrincipal`, ruft `IPlugin::handle_endpoint()` auf, validiert die Plugin-Antwort und veröffentlicht ein gemeinsames OpenAPI-Dokument.

> [!NOTE]
> Der vollständige Implementierungs- und Erweiterungsleitfaden steht unter [Architektur der statischen und dynamischen REST-API](docs/REST_API_ARCHITECTURE_DE.md). Die [englische Fassung](docs/REST_API_ARCHITECTURE.md) wird parallel gepflegt.
>
> Die separate [domänenneutrale Datenbank-Plugin-Architektur](docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
> dokumentiert die neue Query-/Execute-Capability, den migrierten VariantFilter-Pfad und die
> verbleibende ProcessTracker-Migrationsgrenze.

### Request-Fluss

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant R as UserApi / Rocket
    participant G as AuthorizeToken
    participant S as StaticApi
    participant D as DynamicApi-Handler
    participant F as Plugin-Factory
    participant P as Domain-Plugin
    participant DB as Datenquellen-Plugin / Datenbank

    C->>R: HTTP-Request mit sid_token
    R->>G: Session, Gruppen und UMA-Berechtigung prüfen
    G-->>R: Authentifizierter Benutzer

    alt Statische Plattform- oder Patientenroute
        R->>S: Typisierte Query / Body
        S->>DB: Bestehender ApiCalls-/UseCases-Pfad
        DB-->>S: Ergebnis oder ErrorData
        S-->>C: Rocket-JSON / NetworkResponse
    else Dynamische Pluginroute
        R->>D: Generische Plugin-Endpunktbindung
        D->>D: Content-Type und Body-Limit prüfen
        D->>D: Bereinigten PluginPrincipal und Request erzeugen
        D->>F: handle_endpoint(plugin, request)
        F->>P: IPlugin::handle_endpoint
        P->>DB: Neutraler DB-Request oder Legacy-Protocol
        DB-->>P: Neutrales Ergebnis oder Repository-Response
        P-->>D: PluginEndpointResponse oder PluginEndpointError
        D->>D: Status, Content-Type und Header validieren
        D-->>C: Rocket-Antwort
    end
```

Dynamische Routen werden vor dem Rocket-Launch erzeugt. Ein nachträglich geladenes API-Plugin ergänzt keine Routen in einem bereits laufenden Server; dafür ist ein Neustart erforderlich. Funktionszuständigkeiten für CLI- und Kompatibilitätsaufrufe werden über `PluginCatalog.function_owners` aufgelöst.

### Laufzeitstruktur

Der Dienst löst Pfade relativ zu `EZFBACKEND_HOME` auf. Die Hauptkonfiguration wird aus `deployment/config.json` geladen. API-Plugins werden aktiv, wenn ihre Bibliotheken gestaged, erfolgreich über den ABI-v2-Konstruktor `InstantiateV2` geladen und von der Manifest-/Katalogvalidierung der Vertragsversion 6 akzeptiert wurden.

```text
$EZFBACKEND_HOME/
├── Rocket.toml
├── deployment/
│   ├── config.json
│   ├── debug/
│   │   └── plugins/
│   │       ├── libProcessTracker.<ext>
│   │       ├── libVariantFilter.<ext>       # derzeit explizit bauen und stagen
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

Jedes Plugin-Verzeichnis enthält eine englische `README.md` und eine deutsche `README_DE.md` mit Endpunktzuständigkeit, Konfiguration, Funktionen, Build-Kommandos, Tests und Plugin-spezifischen Einschränkungen.

## Projektstruktur

```text
EZF-Backend/
├── BackendSrv/                 # Executable und administrative CLI
├── UserApi/                    # Rocket-API, Auth-Guards, CORS, OpenAPI
├── UseCases/                   # PatientManager und Application-Ports
├── PluginContracts/            # Rust-seitige Plugin-Verträge / SDK
├── PluginHost/                 # Plugin-Lifecycle und Dynamic-Library-Host
├── DatabaseContracts/          # domänenneutrale Datenbankrequests und -ergebnisse
├── Infrastructure/            # Konfiguration und Datenquellen
├── Entities/                  # Modelle, Repositories, Konfigurationsschema
├── Common/                    # gemeinsamer Netzwerk-, Logging- und DB-Code
├── Plugins/
│   ├── ProcessTracker/        # dynamische Prozess-API; README.md + README_DE.md
│   ├── VariantFilter/         # dynamische SNV-API; README.md + README_DE.md
│   ├── Panels/                # Domain-Plugin ohne öffentliche Routen
│   └── Database/
│       ├── MolgenDB/          # MS-SQL-Server-Datenquelle
│       └── Onkostar/          # MySQL-Datenquelle
├── Config/                    # umgebungsspezifische Hauptkonfigurations-Templates
├── Docker/                    # aktuelle Dev-/Test-/Produktions-Dockerfiles
├── Queries/                   # SQL-Wartungs- und Analyseskripte
├── TestData/                  # Beispieldaten
├── docs/
│   ├── DATABASE_PLUGIN_ARCHITECTURE.md    # neutrale DB-Capability und Migration
│   ├── DATABASE_PLUGIN_ARCHITECTURE_DE.md # deutsche Fassung
│   ├── REST_API_ARCHITECTURE.md     # detaillierte englische API-Architektur
│   ├── REST_API_ARCHITECTURE_DE.md  # detaillierte deutsche API-Architektur
│   └── ...                    # Diagramme, Beispiele, Testfälle, Keycloak-Hinweise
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

`make.sh` kopiert `Config/config.json` nach `deployment/config.json`. Der Startup sucht zunächst fest unter `EZFBACKEND_HOME/deployment/config.json`; `deploymentlocation` steht erst nach dem erfolgreichen Laden dieser Datei zur Verfügung. Die JSON-Vorlagen enthalten weiterhin das historische Feld `function_modules`, `MainConfig` deserialisiert es jedoch nicht mehr: Funktionszuständigkeiten werden aus den Pluginmanifesten im `PluginCatalog` aufgebaut.

### Allgemeine Felder

| Feld                  | Bedeutung                                                                                                        |
| --------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `function_modules`    | historisches Vorlagenfeld; vom aktuellen `MainConfig` ignoriert; nach vollständiger Manifest-Migration entfernen |
| `authorization_lists` | klassifiziert Endpunktpfade für Authentifizierungs-/UMA-Verhalten                                                |
| `allowedOrigins`      | exakte CORS-Origin-Allowlist; Credentials sind aktiviert                                                         |
| `servicelocation`     | Binärpfad für versionsbezogene Logik                                                                             |
| `deploymentlocation`  | Deployment-Pfad für OIDC-HTTP-Helfer und Laufzeitoperationen                                                     |
| `loglevel`            | Anwendungs-Loglevel                                                                                              |
| `domain`              | optionale Cookie-Domain                                                                                          |
| `secureCookie`        | setzt das `Secure`-Flag für Session-/State-Cookies                                                               |
| `httpOnlyCookie`      | setzt das `HttpOnly`-Flag für das Session-Cookie                                                                 |
| `cookieExpireSeconds` | Lebenszeit von serverseitiger Session und Browser-Cookie                                                         |
| `baseUrlExtension`    | Mount-Prefix für Domain-Routen und Swagger; aktuelle Vorlagen verwenden `/`                                      |
| `systemuser`          | Identität im Modus `no_login_required` und bei administrativen Operationen                                       |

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

### Zuständigkeit statischer und dynamischer Routen

Statische Plattform-, Identitäts-, Session-, UI-Log- und Patienten-Stammdaten-Handler bleiben in `UserApi::StaticApi` kompiliert. ProcessTracker und VariantFilter veröffentlichen ihre Fachendpunkte über Pluginmanifeste der Vertragsversion 6; `DynamicApi::PluginRouteFactory` erzeugt aus dem validierten Katalog Rocket-Routen und OpenAPI-Operationen. Authentifizierung, Keycloak-/LDAP-Verfahren, UMA-Autorisierung, CORS und die Rocket-Startup-Sequenz bleiben statisch.

Die [Architektur der statischen und dynamischen REST-API](docs/REST_API_ARCHITECTURE_DE.md) beschreibt Startup, Verträge, Request-Flüsse, OpenAPI-Erzeugung und die schrittweise Erstellung beider Endpunkttypen.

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

| Methode | Pfad                          | Eigentümer                   | Innerer `query`-Wert                                                                           |
| ------- | ----------------------------- | ---------------------------- | ---------------------------------------------------------------------------------------------- |
| `GET`   | `/getTableRowCount`           | statische `StaticApi`        | `table=patients[&filter=<Base64 JSON>]`                                                        |
| `GET`   | `/getPatientList`             | statische `StaticApi`        | `table=patients[&filter=<Base64 JSON>]`                                                        |
| `GET`   | `/getProcessListById`         | dynamischer `ProcessTracker` | Templates: `template=true[&includeinactives=false]`; Patient: `template=false&pid=<patientId>` |
| `GET`   | `/getProcessById`             | dynamischer `ProcessTracker` | `template=<bool>&pid=<processId-or-processValueId>[&includeinactives=false]`                   |
| `GET`   | `/getFormById`                | dynamischer `ProcessTracker` | `template=<bool>&pid=<processId-or-processValueId>&fid=<formId>[&includeinactives=false]`      |
| `GET`   | `/getRecursiveFormById`       | dynamischer `ProcessTracker` | `pid=<processValueId>&fid=<formId>&pfvid=<parentFormValueId>[&cfvid=<childFormValueId>]`       |
| `GET`   | `/getFieldExtension`          | dynamischer `ProcessTracker` | `formid=<formId>&fieldid=<fieldId>&optionnames=<names>[&formvalueid=<formValueId>]`            |
| `GET`   | `/getViewByProcessIdRowCount` | dynamischer `ProcessTracker` | `table=patients&pid=<processId>[&filter=<Base64 JSON>]`                                        |
| `GET`   | `/getViewByProcessId`         | dynamischer `ProcessTracker` | `table=patients&pid=<processId>[&filter=<Base64 JSON>]`                                        |
| `GET`   | `/getSnvCache`                | dynamischer `VariantFilter`  | keiner; die authentifizierte Session wählt den Cache                                           |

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

### POST- und Persistenz-Routen

| Methode | Pfad                           | Eigentümer                   | Body                                                  |
| ------- | ------------------------------ | ---------------------------- | ----------------------------------------------------- |
| `POST`  | `/persistLogFromUi`            | statische `StaticApi`        | `LogFromUx`-Objekt                                    |
| `POST`  | `/persistPatient`              | statische `StaticApi`        | `WrapupPatient`                                       |
| `POST`  | `/persistProcessTemplate`      | dynamischer `ProcessTracker` | vom Plugin erwartetes Prozess-Template-JSON           |
| `POST`  | `/persistProcessForm`          | dynamischer `ProcessTracker` | `WrapupProcess`                                       |
| `POST`  | `/persistRecursiveProcessForm` | dynamischer `ProcessTracker` | `WrapupRecursiveProcess`                              |
| `POST`  | `/loadSnvData`                 | dynamischer `VariantFilter`  | `{ "patient_ids": ["<UUID>", "..."] }`; maximal 2 MiB |
| `POST`  | `/filterSnvData`               | dynamischer `VariantFilter`  | typisiertes `FilterSettings`; vollständige gefilterte SNV-Teilmenge |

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

### Swagger und CORS

Mit dem Feature `swagger` ergeben sich beim aktuellen Root-Prefix:

```text
http://127.0.0.1:8081/docs
http://127.0.0.1:8081/openapi.json
```

`openapi_get_routes_spec!` erzeugt die statischen Routen und das Basisdokument. `extend_static_openapi()` ergänzt statische Summaries und Querybeschreibungen, während `PluginRouteFactory::extend_openapi()` die Operationen und deklarierten Queryparameter der geladenen Plugins einträgt. Anschließend markiert `mark_query_parameters_as_multiline()` den gemeinsamen äußeren Parameter `query`; eine einzige finale `/openapi.json`-Route liefert das zusammengeführte Dokument. Projektspezifisches Swagger-CSS und -JavaScript ersetzen die eingebetteten Assets, damit lange Querywerte in einem breiteren mehrzeiligen Feld bearbeitet werden können.

CORS vergleicht exakt gegen `allowedOrigins`, aktiviert Credentials, erlaubt die Header `content-type` und `x-api-key` und meldet `POST, GET, PATCH, OPTIONS`. Ein nicht erlaubter Preflight erhält `403`.

Der detaillierte OpenAPI-, Querymetadata- und Swagger-Ablauf ist im [REST-API-Architekturleitfaden](docs/REST_API_ARCHITECTURE_DE.md) beschrieben.

## Administrative CLI

Operative Kommandos sind durch die Kenntnis des effektiv von Rocket verwendeten `secret_key` geschützt. Die Autorisierung erfolgt, bevor Konfiguration, Plugins oder Datenbankoperationen initialisiert werden.

### Empfohlener Wrapper

```bash
./02-ezf-backend.sh init
./02-ezf-backend.sh status
./02-ezf-backend.sh connect
./02-ezf-backend.sh sysuser
./02-ezf-backend.sh raw -s  #Startet den Server mit der Swagger UI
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
-s, --swagger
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

EZF-Backend trennt die statische HTTP-/Sicherheitsplattform von dynamisch geladenen Domain- und Datenquellen-Bibliotheken. API-fähige Domain-Plugins exportieren ein frameworkneutrales Manifest; sie exportieren keine Rocket-Routen und besitzen weder Login, Cookies, Keycloak-/LDAP-Tokens, CORS noch den Serverstart.

Vertrag, Startup-Sequenz, Endpunkterstellung, OpenAPI-Integration und Testcheckliste sind vollständig in der [Architektur der statischen und dynamischen REST-API](docs/REST_API_ARCHITECTURE_DE.md) dokumentiert.

Datenbankgestützte Domain-Plugins sollen die [domänenneutrale Datenbank-Plugin-Architektur](docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md) verwenden. `VariantFilter`, beide ProcessTracker-Reads für Prozesslisten, der Prozess-/Formularlisten-Read, beide Formularfeld-Reads, der Field-Extension-Read, beide Process-View-Reads und der Dataset-Export nutzen bereits `DatabaseContracts` und `IPlugin::execute_database`; die übrigen ProcessTracker-Use-Cases verbleiben bis zu ihrer schrittweisen Migration auf dem Protocol-/Repository-Pfad.

### Plugin-Dokumentation

| Plugin           | Typ         | Aktuelle API-Rolle                                                                                                      | Dokumentation                                                                                      |
| ---------------- | ----------- | ----------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `ProcessTracker` | Domain/API  | exportiert Prozess-, Formular-, Field-Extension-, View- und Prozess-Persistenz-Endpunkte sowie Funktionszuständigkeiten | [Deutsch](Plugins/ProcessTracker/README_DE.md) · [English](Plugins/ProcessTracker/README.md)       |
| `VariantFilter`  | Domain/API  | exportiert `/loadSnvData`, `/getSnvCache` und `/filterSnvData`; verwendet opake, aus der Session abgeleitete Cache-Schlüssel | [Deutsch](Plugins/VariantFilter/README_DE.md) · [English](Plugins/VariantFilter/README.md)         |
| `Panels`         | Domain      | exportiert ein Manifest der Vertragsversion 6, derzeit jedoch keinen öffentlichen REST-Endpunkt                         | [Deutsch](Plugins/Panels/README_DE.md) · [English](Plugins/Panels/README.md)                       |
| `MolgenDB`       | Datenquelle | Microsoft-SQL-Server-Implementierung für die interne Verwendung durch Domain-Plugins                                    | [Deutsch](Plugins/Database/MolgenDB/README_DE.md) · [English](Plugins/Database/MolgenDB/README.md) |
| `Onkostar`       | Datenquelle | MySQL-Patienten-Identifier-Quelle ohne öffentlichen REST-Endpunkt                                                       | [Deutsch](Plugins/Database/Onkostar/README_DE.md) · [English](Plugins/Database/Onkostar/README.md) |

### Lade-, Katalog-, Lebenszyklus- und Endpunktvertrag der Version 6

1. `UserApi::startApi()` ruft `Factory::load_plugins_with_policy()` auf, bevor Rocket-Routen erzeugt werden. `ProcessTracker` und `VariantFilter` sind dabei als Pflichtplugins konfiguriert; weitere gefundene Plugins sind optional.
2. `PluginManager` öffnet jede Plattformbibliothek, löst den ABI-v2-Konstruktor `InstantiateV2` auf; der Konstruktor initialisiert das Plugin, danach validiert der Host Runtime- und Manifestnamen und hält `libloading::Library` während der gesamten Lebenszeit des Pluginobjekts.
3. `PluginCatalog` validiert Vertragsversion, Namen, Funktionszuständigkeiten, Endpunkt-IDs, Eindeutigkeit von `(Methode, Pfad)`, reservierte statische Routen, Querymetadata, Request-Body-Beschreibungen/-Beispiele, Medientypen und Body-Limits.
4. `PluginRouteFactory` wandelt Katalog-Endpunktbeschreibungen in generische Rocket-Routen und OpenAPI-Operationen um.
5. Der generische Handler führt `AuthorizeToken` aus, validiert Transportgrenzen, erzeugt einen bereinigten `PluginPrincipal` und ruft `IPlugin::handle_endpoint()` über die Factory auf.
6. CLI- und Kompatibilitätsoperationen lösen die Funktionszuständigkeit über `PluginCatalog.function_owners` auf; das historische Feld `function_modules` ist nicht mehr maßgeblich.

Das Vorhandensein einer Bibliothek auf dem Dateisystem genügt nicht. Sie muss im gescannten Laufzeitpfad liegen, den ABI-v2-Konstruktor `InstantiateV2` exportieren, erfolgreich initialisieren und ein gültiges Manifest liefern. Dynamische API-Routen stehen beim Rocket-Startup fest; das Hinzufügen oder Entfernen eines API-Plugins erfordert einen Neustart. Der aktuelle Workspace und das Staging-Skript enthalten `VariantFilter`, sodass seine Routen erkannt werden, wenn die frisch gebaute Bibliothek im gescannten Deployment-Pluginverzeichnis liegt.

Dynamische POST-Endpunkte können einen `PluginRequestBodyDescriptor` mit Beschreibung und strukturiertem `serde_json::Value`-Beispiel hinterlegen. Das gemeinsame OpenAPI-Dokument veröffentlicht diesen Wert als Beispiel des Request-Media-Types. Swagger UI zeigt dadurch einen realistischen Payload an und befüllt **Try it out**, ohne dass die generische Pluginroute eine typisierte Rocket-Handler-Signatur benötigt.

Wenn eine Backend-Session explizit entfernt wird oder abläuft, erzeugt `UserApi` denselben undurchsichtigen Session-Identifier wie in `PluginPrincipal.session_id` und verteilt `IPlugin::on_session_closed()` über die Plugin-Factory. `VariantFilter` führt die daraus resultierende Cache-Bereinigung vollständig im Plugin aus; in `UserApi` existiert kein VariantFilter-spezifischer Cache-Adapter mehr und der rohe `sid_token` wird niemals an Plugins übergeben. Fehler eines Lebenszyklus-Callbacks werden protokolliert und verhindern nicht das Verwerfen der Backend-Session.

### API-fähiges Plugin ergänzen

1. Crate mit `[lib] crate-type = ["cdylib"]` und optional `"rlib"` für direkte Tests ergänzen;
2. `IPlugin` implementieren, `CreatePlugin()` nebenwirkungsfrei halten und über `declare_plugin!` exportieren;
3. ein eindeutiges `PluginManifest` der Vertragsversion 6 mit Funktionen und `PluginEndpointDescriptor`-Werten zurückgeben;
4. Queryparameter, Summaries, Content-Types, endliche Body-Limits und strukturierte Request-Beispiele für dynamische POST-Endpunkte im Manifest deklarieren;
5. Endpunkt-IDs in `handle_endpoint()` dispatchen und frameworkneutrale Responses/Fehler zurückgeben;
6. Bibliothek und Laufzeitdateien in das Staging aufnehmen und jeden Pfad zentral autorisierungsseitig klassifizieren;
7. das Plugin in eigener deutscher und englischer README dokumentieren;
8. Host und alle dynamischen Bibliotheken gemeinsam neu bauen und Katalogvalidierung, Rocket-Routing, OpenAPI, Authentifizierung, Fehler sowie echtes Library-Laden testen.

> [!WARNING]
> Die Dynamic-Library-Grenze verwendet keine Rust-Trait-Objekte mehr. ABI v2 verwendet einen opaken Instanz-Handle, eine versionierte C-kompatible Function-Table, geliehene Byte-Slices, explizite Freigabe der vom Erzeuger allokierten Puffer und Panic-Abschirmung. Der logische Pluginvertrag bleibt Version `6`; Änderungen am JSON-Vertrag werden getrennt von Änderungen der binären ABI versioniert. ABI-relevante Änderungen an C-Layout oder Aufrufkonvention erfordern die nächste ABI-Konstruktversion. Der Host führt Plugins über pluginbezogene Runtime-Locks aus, sodass Plugin-Callbacks re-entrant in die Factory zurückkehren können, ohne den globalen Manager-Lock zu halten.

## Produktions-Readiness und CI-Gates

Der Backend-Prozess stellt zwei unauthentifizierte Betriebsendpunkte bereit:

- `GET /healthz` ist der Liveness-Check. Er prüft ausschließlich, ob der HTTP-Prozess antwortet, und darf deshalb nicht von Datenbank oder Plugins abhängen.
- `GET /readyz` ist der Readiness-Check. Er liefert HTTP `200` nur dann, wenn die für die API erforderlichen Plugins `ProcessTracker` und `VariantFilter` geladen sind und die konfigurierte `DataSource`-Capability einen schreibfreien `SELECT 1` erfolgreich ausführt. Andernfalls wird HTTP `503` geliefert. Interne Datenbankfehler werden nur serverseitig geloggt.

Der Production-GitHub-Workflow ist kein reiner Docker-Build mehr. Vor einer Veröffentlichung müssen Formatierung, Shell-Syntax, Konfigurations-JSON, der vollständige Workspace-Test inklusive Dynamic-Library-Integrationstest und ein vollständiger Release-Build mit `--locked` erfolgreich sein. Erst danach wird das Production-Image gebaut; Push nach GHCR erfolgt nur bei einem Push auf `main` oder bei einem manuellen Workflow-Lauf, der auf `main` ausgeführt wird.

Das Production-Image ist ein Multi-Stage-Image mit gepinnter Rust-Version und unprivilegiertem Runtime-Benutzer. Anwendungskonfiguration, DB-Plugin-Konfiguration, `database.ini` und `ROCKET_SECRET_KEY` werden nicht in das Image eingebaut, sondern zur Laufzeit bereitgestellt. Der Container besitzt zusätzlich einen Docker-Healthcheck auf `/healthz`.

## Docker, CI und Reverse Proxy

### Aktuelle Dockerfiles

`Docker/dockerfile_prod` ist das Production-Runtime-Image. Es verwendet einen gepinnten Multi-Stage-Build, installiert nur Runtime-Abhängigkeiten, läuft als unprivilegierter Benutzer, enthält einen `/healthz`-Healthcheck und startet `BackendSrv` direkt. Produktionskonfiguration und Secrets werden nicht in das Image kopiert.

`Docker/Dockerfile` bleibt das bestehende Entwicklungs-/Build-Image. Es ist nicht das Artefakt des Production-Gates.

Die Produktions-`.dockerignore` schließt Runtime-Konfiguration, Secrets und `database.ini` explizit aus dem Docker-Build-Kontext aus; `Cargo.lock` bleibt für reproduzierbare `--locked`-Builds im Kontext.

### GitHub Actions

Der Production-Workflow ist ein verpflichtender Verify-then-Publish-Flow: Formatierung, Shell-Syntax, JSON-Syntax, Workspace-Tests, Dynamic-Library-Integrationstest und Release-Build laufen vor dem Container-Build. GHCR-Pushes sind auf `main` begrenzt.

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
- den aktuellen Dynamic-Library-Handle-Lebenszyklus beibehalten und die Rust-Trait-Objekt-Grenze durch eine stabile Plugin-ABI ersetzen;
- den re-entranten ProcessTracker-zu-MolgenDB-Lock-Pfad im Plugin-Manager entfernen;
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

Bibliotheksstruktur, Plattform-Erweiterung, Vertragsversion `6` und das exportierten ABI-v2-Konstruktor `InstantiateV2` prüfen. Veraltete Bibliotheken der Version 5 und älter entfernen und Host sowie sämtliche Plugins mit derselben Toolchain und demselben Abhängigkeitsgraphen neu bauen. Bei hängenden Aufrufen den globalen Plugin-Manager-Mutex und re-entrante Domain-zu-Datenbank-Pluginaufrufe untersuchen.

### Stabile Plugin-ABI v2

Der Workspace trennt den logischen Pluginvertrag (`PLUGIN_CONTRACT_VERSION = 6`) von der Dynamic-Library-ABI (`PLUGIN_ABI_VERSION_V2 = 2`). Der exportierte Konstruktor `InstantiateV2` erhält einen Pointer auf `PluginHostServicesV2` und liefert eine opake `PluginInstanceV2`. Jeder abbrechbare ABI-Vorgang erhält zusätzlich ein `PluginCancellationV2`-Token. Caller-Timeouts und Unload-Anforderungen setzen dieses Token und warten darauf, dass das Plugin kooperativ abbricht; der Host beendet niemals Plugin-Threads zwangsweise und entlädt keine Bibliothek, solange noch Plugin-Code ausgeführt wird. Pluginaufrufe übertragen nur C-kompatible Pointer/Längen und serialisierte JSON-Bytes; die Ownership von Antwortpuffern ist explizit und wird zur Freigabe immer an die erzeugende Seite zurückgegeben. Plugin-Callbacks fangen Rust-Panics ab, bevor sie die ABI-Grenze überschreiten können.

Das bestehende `IPlugin`-Trait bleibt ein internes Rust-Implementierungsdetail und wird über einen hostseitigen `PluginProxy` an die ABI adaptiert. Dadurch bleiben bestehende Factory-Nutzer erhalten, ohne ein Rust-Trait-Objekt über `libloading` zu exportieren.

### Docker-Container bleibt aktiv, aber Port 8081 antwortet nicht

Das aktuelle Image-Kommando lautet `tail -f /dev/null`; es startet den Dienst nicht. Die Binärdatei explizit ausführen oder den Dockerfile-Entrypoint ersetzen.

## Lizenz

Die Workspace-Crate-Metadaten deklarieren `MIT OR Apache-2.0`. Vor einer Distribution müssen die zugehörigen Lizenztexte und alle Verpflichtungen der eingebetteten Drittanbieterkomponenten enthalten sein.

Als Autoren sind in den Crate-Metadaten unter anderem Anselm Hoppmann, Georg Kohnke, Frederik Voigt und Jonas Gassenschmidt aufgeführt.

## PluginHost P2-Produktions-Testmatrix

Für den belastbaren Plugin-Lifecycle-Stresstest steht eine eigene, explizit zu startende P2-Suite zur Verfügung. Sie verwendet reale Dynamic Libraries über die produktive PluginHost-ABI und deckt vier Gates ab:

- `p2_long_running_plugin_stress`: parallele Endpoint-Aufrufe über eine längere Laufzeit.
- `p2_repeated_load_unload_soak`: wiederholte echte Load/Unload-Zyklen mit Registry- und Reload-Prüfung.
- `p2_resource_handle_and_thread_leak_check`: Linux-basierte Prüfung von File Descriptors, Threads und verbleibenden Dynamic-Library-Mappings über viele Zyklen.
- `p2_multi_plugin_load_and_call_stress`: paralleles Laden der bereits vorhandenen Plugins `PluginHostIntegration`, `VariantFilter` und `ProcessTracker`, paralleler Host-Traffic und paralleler Unload.

Die Tests sind absichtlich mit `#[ignore]` markiert, damit normale Unit-/Integrationstestläufe nicht durch Langläufer blockiert werden. Lokal kann die vollständige P2-Suite mit folgendem Befehl gestartet werden:

```text
cargo test -p PluginHost --test pluginhost_p2 -- --ignored --nocapture
```

Die Belastung lässt sich über `EZF_P2_STRESS_SECS`, `EZF_P2_SOAK_CYCLES`, `EZF_P2_LEAK_CYCLES`, `EZF_P2_MULTI_PLUGIN_COUNT`, `EZF_P2_STRESS_WORKERS`, `EZF_P2_MULTI_PLUGIN_WORKERS` und `EZF_P2_MULTI_PLUGIN_SECS` parametrisieren. Für Linux prüft das Leak-Gate `/proc/self/fd`, `/proc/self/task` und `/proc/self/maps`.

Der manuelle Workflow `.github/workflows/PluginHost_P2.yml` führt diese P2-Matrix auf Ubuntu mit produktionsnahen Standardwerten aus.
