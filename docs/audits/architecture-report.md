# Architektur-Audit: Wartbarkeit, Erweiterbarkeit und Artefakte

Stand: 2026-07-02  
Methode: statische Read-only-Analyse. Es wurden keine Builds, Tests oder Datenbankpruefungen ausgefuehrt.

## Kurzfazit

Das Backend hat eine erkennbare Schichtenidee: `BackendSrv` startet die Anwendung, `UserApi` stellt Rocket-Routen bereit, `UseCases` orchestriert Protokolle und Operationen, `Infrastructure` waehlt File- oder DB-Requests, `Entities` enthaelt Daten- und Repository-Typen, `Common` buendelt Logging/DB/Helper, und DB-/Fachlogik steckt in Plugins.

Die Wartbarkeit leidet aber stark unter globalen Singletons, stringbasierten Protokollen, dynamischen Downcasts, vielen `unwrap`-/`unimplemented`-Pfaden und Build-Skripten, die `Cargo.toml` waehrend normaler Builds ueberschreiben. Erweiterbarkeit ist ueber Plugins moeglich, aber neue Use-Cases muessen aktuell an mehreren Stellen synchron erweitert werden.

## Systembild

Primaerer Ablauf:

1. `BackendSrv/src/main.rs` ruft `prepareStartup()` auf und startet anschliessend die API ueber `ApiStartUp::startApi()` (`BackendSrv/src/main.rs:38`, `BackendSrv/src/main.rs:119`).
2. `Infrastructure::MainSetup` laedt die Hauptkonfiguration aus `deployment/config.json`, initialisiert globale Factories und registriert den Logger (`Infrastructure/src/MainSetup.rs:145` bis `Infrastructure/src/MainSetup.rs:176`).
3. `UserApi` registriert Rocket-Routen je nach Feature `login_required` oder `no_login_required` (`UserApi/src/ApiHelper/ApiStartUp.rs:37`, `UserApi/src/ApiHelper/ApiStartUp.rs:77`).
4. API-Funktionen rufen `ApiCalls` und danach `UseCases::ApplyPatientManager` auf. `ApplyPatientManager` haelt einen globalen Mutex und baut daraus eine Domain-Operation (`UseCases/src/lib.rs:257` bis `UseCases/src/lib.rs:271`).
5. `UseCases::PatientManager` laedt bei Datenbankzugriffen Plugins und delegiert an deren Domain-Operationen (`UseCases/src/PatientManager.rs:170` bis `UseCases/src/PatientManager.rs:190`).
6. `Infrastructure::BuildOperationHandler` erzeugt je nach `KindOfDataAccessType` File- oder Database-Requests und Load-/Save-Operationen (`Infrastructure/src/lib.rs:53` bis `Infrastructure/src/lib.rs:75`).
7. `Common` kapselt Datenbankzugriffe, SQL-Building, Logging und Hilfsfunktionen. Die MolgenDB-/Onkostar-Plugins enthalten konkrete SQL-Skripte und Transformationslogik.

## Positive Architekturmerkmale

- Der Workspace ist fachlich in mehrere Crates getrennt (`Cargo.toml:1` bis `Cargo.toml:16`).
- Es gibt explizite Interface-Traits fuer Plugins, Operationen, Datenquellen, Requests und Responses (`UseCases/src/Interfaces/IPlugin.rs:28`, `UseCases/src/Interfaces/IResponse.rs:6`).
- Datenbankzugriff und Fachtransformationen sind ueber Plugins erweiterbar. Plugins werden dynamisch geladen (`UseCases/src/Plugin/PluginManager.rs:265` bis `UseCases/src/Plugin/PluginManager.rs:292`).
- SQL-Skripte liegen grossteils ausserhalb des Rust-Codes unter `Plugins/Database/MolgenDB/sqlscripts/` und `Plugins/Database/Onkostar/sqlscripts/`.
- Fuer einige komplexe Ablaufe gibt es Mermaid-Sequenzdiagramme in `docs/`.

## Wartbarkeitsrisiken

### Globale Singletons und versteckte Laufzeitabhaengigkeiten

`MainConfigFactory`, `ConfigUsergroupFactory`, der Plugin-Manager und der `PatientManager` werden global ueber `OnceLock<Mutex<_>>` gehalten (`Infrastructure/src/MainSetup.rs:202` bis `Infrastructure/src/MainSetup.rs:215`, `UseCases/src/lib.rs:247` bis `UseCases/src/lib.rs:265`, `UseCases/src/Plugin/mod.rs:80` bis `UseCases/src/Plugin/mod.rs:93`). Das erschwert Tests, parallele Ausfuehrung und kontrollierte Initialisierung. Besonders riskant: `getConfig()` ruft intern `getInstance(None)` auf, dessen Initialisierung `config.unwrap()` verwendet (`Infrastructure/src/MainSetup.rs:202` bis `Infrastructure/src/MainSetup.rs:215`).

### Stringbasierte Protokolle statt typisierter Kommandos

Viele Use-Cases werden ueber Strings, Separatoren und Enums rekonstruiert. Beispiele sind `GeneralFunctionFactory::CreateProtocol` (`UseCases/src/lib.rs:187` bis `UseCases/src/lib.rs:230`) und Datenbankparameter wie `database|params` (`UseCases/src/PatientManager.rs:170` bis `UseCases/src/PatientManager.rs:188`). Dadurch werden Fehler erst zur Laufzeit sichtbar, und Erweiterungen benoetigen Wissen ueber implizite Stringformate.

### Dynamische Downcasts als Kopplungspunkt

Responses und Repositories werden wiederholt per Trait-Object und Downcast ausgewertet, z.B. in `prepareStartup()` (`Infrastructure/src/MainSetup.rs:150` bis `Infrastructure/src/MainSetup.rs:168`) und in Tests (`Infrastructure/src/Test/mod.rs:89` bis `Infrastructure/src/Test/mod.rs:113`). Das reduziert Typsicherheit und macht Refactorings teuer.

### Unsafe Send/Sync und Lifetime-Umgehungen

Viele DTOs, Repositories und Datenquellen deklarieren manuell `unsafe impl Send/Sync` ohne sichtbare Sicherheitsbegruendung. Die Suche findet diese Muster in Kernmodulen wie `UseCases/src/PatientManager.rs:27`, `Infrastructure/src/Datasource/File.rs:31`, `Entities/src/Repositories/ConfigRepository.rs:20` und mehreren Plugins. Zusaetzlich wandelt `to_static_str` dynamische Strings per `Box::leak` in `'static` um (`Common/src/Helper/mod.rs:181` bis `Common/src/Helper/mod.rs:182`).

### Build-Logik veraendert getrackte Manifeste

Mehrere `build.rs`-Dateien lesen `Cargo_template.toml` und schreiben `Cargo.toml` zurueck, z.B. `UserApi/build.rs:72` bis `UserApi/build.rs:75` und `BackendSrv/build.rs:87` bis `BackendSrv/build.rs:90`. Damit kann ein normaler Build den Arbeitsbaum aendern. Das verschlechtert Reproduzierbarkeit, CI-Verhalten und lokale Diagnose.

### Fehlerbehandlung ist uneinheitlich

Es gibt viele `unwrap`, `expect`, `panic!`, `unimplemented!` und `todo!` in API-, Auth-, DB- und Plugin-Pfaden. Beispiele: `/version` panikt bei fehlendem Backend-Binary (`UserApi/src/RestApi/ApiDef.rs:207` bis `UserApi/src/RestApi/ApiDef.rs:212`), unbekannte Protokolle enden in `unimplemented!()` (`UseCases/src/lib.rs:230`), und Auth-Claims werden direkt entpackt (`UserApi/src/ApiHelper/RequestGuards/JwTokenManager.rs:74` bis `UserApi/src/ApiHelper/RequestGuards/JwTokenManager.rs:90`).

## Erweiterbarkeit

Die Plugin-Idee ist stark, aber der Erweiterungspfad ist nicht kapselnd genug:

- Ein neuer API-Use-Case braucht typischerweise neue Route, neues `GeneralFuncton`-Mapping, neuen `KindOfUserFunction`-/Repo-/Access-Type-Pfad, Plugin-Protokoll und Transformationslogik.
- `IPlugin::buildProtocol` hat eine Default-Implementierung mit `unimplemented!()` (`UseCases/src/Interfaces/IPlugin.rs:69` bis `UseCases/src/Interfaces/IPlugin.rs:70`), wodurch fehlende Implementierungen erst zur Laufzeit auffallen.
- Die dynamische Plugin-Ladung per `libloading` erlaubt Erweiterbarkeit, hat aber keine erkennbare Vertrauens- oder Signaturpruefung (`UseCases/src/Plugin/PluginManager.rs:265` bis `UseCases/src/Plugin/PluginManager.rs:292`).
- Die API hat viele doppelte Routenvarianten fuer `login_required` und `no_login_required`, wodurch Sicherheits- und Verhaltenfixes doppelt gepflegt werden muessen.

## Architekturartefakte

Vorhandene Artefakte:

- `docs/mainsequence.mmd`: Mermaid-Sequenz fuer parallele REST-Requests und Backend/User-API/DB-Modul-Ablauf (`docs/mainsequence.mmd:1`).
- `docs/login.mmd`: Mermaid-Sequenz fuer Login, OpenID-Konfiguration, JWT-Decode, Cookie und Persistierung (`docs/login.mmd:1`).
- `docs/logout.mmd`: Mermaid-Sequenz fuer Logout und Token-Entfernung (`docs/logout.mmd:1`).
- `docs/TestCases/*.json`: 25 JSON-Testfaelle als fachliche Beispiele.
- `docs/filterpatientdrop.json`, `docs/filtersampleview.json`, `docs/process_templates.json`, `docs/recursive_template.json`: Beispiel- und Template-Daten.
- `Config/*.json` und `deployment/*.json`: Laufzeit- und Profilkonfigurationen.
- `Cargo.toml`, `*/Cargo.toml`, `*/Cargo_template.toml`: Workspace- und Feature-Struktur.
- `.github/workflows/*.yml`, `Docker/dockerfile_*`, `run_make*.sh`: Build-, Container- und Deployment-Artefakte.
- `Plugins/Database/*/sqlscripts/`: technische SQL-Artefakte.

Fehlende oder schwache Artefakte:

- Keine gefundenen ADRs oder Architekturentscheidungsprotokolle.
- Kein Root-README mit Systemkontext, Betriebsmodell, Sicherheitsmodell und lokaler Entwicklungsanleitung.
- Keine C4-/Komponentendiagramme fuer Crate- und Plugin-Grenzen.
- Kein dokumentierter Auth-/Session-Vertrag, obwohl der Code sicherheitskritische JWT-/Cookie-Logik enthaelt.
- Keine dokumentierte Regel, welche Config-Dateien fuer Dev/Test/Prod massgeblich sind.

## Empfohlene zusaetzliche Audits

- Security/Auth/Secrets: dringend, weil JWT-Expiry, API-Key, Rocket-Secret und no-login-Builds konkrete Risiken zeigen.
- Betriebs-/Deployment-Audit: Dockerfiles, `run_make*.sh`, CI und Config-Profile driften sichtbar auseinander.
- Test-/CI-Audit: CI baut/pusht Images, ist aber kein Qualitaetsgate; Backend-Tests sind stark umgebungsabhaengig.
- Datenintegritaets-Audit: Transaktionsmakros, Import/Export und Persistenzpfade sollten separat geprueft werden.
- Observability-/Logging-Audit: Logging enthaelt potenziell sensible Daten und Query-/Tokennahe Inhalte.

