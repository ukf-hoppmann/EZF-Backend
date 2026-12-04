# REST-API-Architektur

> Quellstand: 4. Dezember 2026. Dieses Dokument beschreibt die aktuelle Rocket-API und das dynamische Plugin-Routing im Repository.


> **Dependency-Quellstrategie:** Das verschachtelte Submodul `Plugin-Platform/Plugin-SDK` und die unveränderliche Git-Revision in `Plugins/VariantFilter` zeigen beide auf `ee994ace5f8f032edd3502354b949d148bfb5e54`. Das Root-`Cargo.toml` patcht die SDK-Git-URL auf das lokale `PluginContracts`-Crate. Dessen Abhängigkeiten `DatabaseContracts` und `PluginAbi` sind lokale Geschwisterpfade; damit löst der Backend-Root-Dependency-Graph jedes SDK-Crate nur einmal auf. Die Root-`Cargo.lock` ist die einzige maßgebliche Lockdatei des Backend-Workspaces.

## 1. Architekturgrenze

Die REST-API besteht aus einer statischen Anwendungs-/API-Schicht und manifestgesteuerten Plugin-Endpoints.

- `UserApi` besitzt Rocket, HTTP-Request-/Response-Übersetzung, Authentifizierungs-Guards, Cookie-/Session-Policy, statische Endpoints, Readiness und dynamisches Route-Mounting.
- `PluginHostInstance` besitzt Plugin-Laden, Registry/Katalog, Execution Admission, Plugin-Lifecycle und hostbezogene Capabilities.
- Domain-Plugins besitzen fachliches Verhalten und beschreiben ihre HTTP-Oberfläche über `PluginManifest` / `PluginEndpointDescriptor`.
- DataSource-Plugins besitzen Datenbanktreiber-Verhalten und veröffentlichen keine REST-Endpoints.
- `Plugin-Platform/Plugin-SDK/PluginContracts` definiert den logischen Plugin-/API-Vertrag; `PluginAbi` definiert die binäre Grenze.

Die Runtime erhält eine vollständig aufgebaute `PluginHostConfig`. Sie liest weder `ApplicationConfig` noch Umgebungsvariablen oder eine globale Factory. Die Backend-spezifische Übersetzung der Umgebungsvariablen liegt in `BackendSrv/src/plugin_host_config.rs`; `AppState` erhält die Host-Instanz und Anwendungsdienste explizit.


`Plugin-Platform` ist ein Git-Submodul mit eigenem Cargo-Workspace und enthält die Runtime-Crates sowie das verschachtelte `Plugin-SDK`-Submodul. Die SDK-Packages besitzen einen eigenen Cargo-Workspace. Das Backend-Root löst SDK-Abhängigkeiten über lokale Pfade auf, einschließlich des Root-Patches für VariantFilter.

## 2. Route-Gruppen und Mounting

Die statische API wird in zwei Gruppen gemountet:

### Am Root gemountete Routen

| Route | Zweck |
|---|---|
| `GET /login` | Normales OIDC-Login; im Debug-Build mit `component-test-auth` erzeugt dieselbe GET-Route eine synthetische Test-Session |
| `GET /logout` | Logout und Session-Cleanup |
| `GET /redirect` | Callback des Identity Providers |
| `GET /isAuthenticated` | Authentifizierungsstatus der Session |
| `GET /healthz` | Liveness-Antwort (`ok`) |
| `GET /readyz` | Vollständige Anwendungs-/Plugin-/Datenbank-Readiness |
| `OPTIONS /<_..>` | CORS-/Preflight-Catch-all |

### Unter dem Base-Path gemountete statische Routen

Folgende Routen werden unter dem konfigurierten `MainConfig.baseUrlExtension` (durch die API normalisiert) montiert:

| Route | Zweck |
|---|---|
| `GET /getLogout` | Logout-Aktion für das Frontend |
| `GET /getLogoutUrl` | Auswahl der Frontend-/Provider-Logout-URL |
| `GET /version` | Backend-Versionsinformation |
| `GET /pluginCatalog` | Authentifizierter Katalog der Domain-Plugins mit Endpoints |
| `GET /getLoginUrl` | Im OpenAPI beschriebener statischer Login-URL-Endpoint |
| `POST /persistLogFromUi` | Im OpenAPI beschriebener UI-Log-Endpoint |

Dynamische Plugin-Endpoints werden unter demselben Base-Path gemountet. Der Manifest-Pfad ist relativ; das Deployment-Präfix darf nicht in den Plugin-Descriptor hineinkodiert werden.

Swagger UI (sofern aktiviert) liegt unter `<baseUrlExtension>/docs`; das OpenAPI-JSON wird entsprechend der API-Routenkonfiguration unter `<baseUrlExtension>/openapi.json` bereitgestellt.

## 3. Startup und Route-Erzeugung

`UserApi::ApiHelper::ApiStartUp::startApi` führt vor der Annahme von Requests folgende Kompositionsschritte aus:

1. Erhält ein `AppState`, das bereits die explizite `PluginHostInstance` enthält.
2. Lädt Domain-/API-Bibliotheken aus dem konfigurierten Plugin-Root mit `PluginLoadPolicy::optional_all()` und der typisierten Runtime-Konfiguration des Hosts.
3. Lädt DataSource-Plugins aus `<plugin_root>/database/<Unterverzeichnis>`.
4. Verlangt, dass genau ein DataSource-Plugin ausgewählt werden kann. Eine fehlende oder mehrdeutige DataSource ist ein Startup-Kompositionsfehler.
5. Erstellt den Snapshot der aktiven Domain-API aus den Manifesten erfolgreich geladener Domain-Plugins. Der PluginHost aktualisiert diesen unveränderlichen Snapshot unter demselben Manager-Lock wie seinen Endpoint-Route-Index.
6. Prüft, ob jeder von einem aktiven Domain-Plugin deklarierte Endpoint im Route-Index vorhanden ist und ob alle Endpoint-besitzenden Domain-Plugins gesund sind.
7. Erzeugt aus den validierten Manifesten den Katalog und dynamische Rocket-Routen.
8. Mountet statische und dynamische Routen und startet Rocket im API-Thread.

Es gibt keine zentral gepflegte Liste von API-Pfaden mehr. Der PluginHost-Snapshot ist die maßgebliche Quelle der aktiven Domain-API-Oberfläche. DataSource-Plugins und Domain-Plugins ohne Endpoints werden ausgeschlossen. Ein leerer oder intern inkonsistenter API-Snapshot verhindert den Start und führt bei `/readyz` zu HTTP `503`.

Fehler beim Laden optionaler Plugins werden protokolliert. Ein Plugin, dessen Manifest vor der Aktivierung nicht akzeptiert wird, kann keine Endpoints zum aktiven Snapshot beitragen. Ob ein solcher Ladefehler den Start blockiert, wird separat über die `PluginLoadPolicy` (required versus optional) entschieden. Der aktive Snapshot beschreibt bewusst den tatsächlich geladenen Zustand und nicht lediglich auf Datenträger entdeckte Bibliotheken.

## 4. Dynamischer Endpoint-Vertrag

Die aktuelle `PLUGIN_CONTRACT_VERSION` ist **12**. Davon unabhängig sind:

- `PLUGIN_ABI_VERSION_V2 = 2` – binäre Dynamic-Library-ABI;
- PluginIpc-Protokollversion `1.0` – Nachrichtenframing zwischen Host und Worker;
- SDK-Cargo-Paketversion `1.0.8` – Paketmetadaten.

Ein Manifest enthält Plugin-Namen, Plugin-Paketversion, `PluginKind` (`Domain` oder `DataSource`) und Endpoint-Descriptors. Ein Descriptor enthält mindestens eine stabile ID, HTTP-Methode, Pfad, Response-Medientyp und Metadaten zur Verarbeitung von Request-Body/Query sowie zur OpenAPI-Erzeugung. Der Host akzeptiert aktuell Manifest-Verträge der Versionen 8 bis 12. Der Katalog validiert Contract-Version, normalisierte Pfade, doppelte Plugin-Namen, Endpoint-IDs und Kollisionen aus HTTP-Methode plus Pfad.

Die Endpoint-Autorisierung wird je `PluginEndpointDescriptor` deklariert: `permission_checked` prüft Ressource und HTTP-Scope über UMA ohne Prozess-Claim; `authenticated_only` erfordert eine gültige Backend-Session und überspringt die zusätzliche UMA-Prüfung (Contract v10); `process_scoped` ergänzt einen Claim aus `pid`; `template_scoped` verwendet `pid` bei `template=true` als Vorlagen-ID, andernfalls wird der zugehörige Prozess zur Prozesswert-ID aufgelöst (Contract v11). Fehlende oder nicht auflösbare Prozess-IDs werden bei scoped Endpoints abgewiesen; einen konfigurationsbasierten Blacklist-Fallback gibt es nicht.

Unterstützte HTTP-Methoden der Plugin-API sind GET, POST, PUT, PATCH und DELETE. Die aktuellen Helper umfassen `get` und `post`; Endpoint-Descriptors können explizite Query- und Request-Body-Metadaten enthalten. Ein GET-Helper kann den üblichen Parameter `query` beschreiben. Spezielle Parameter wie `pid` werden explizit deklariert. Der `post`-Helper verwendet standardmäßig `application/json` und ein JSON-Body-Limit von 2 MiB.

Grenzwerte aus `PluginContracts::ApiContract`:

| Konstante | Wert | Bedeutung |
|---|---:|---|
| `JSON_BODY_LIMIT` | 2 MiB | Standardlimit für JSON-Request-Bodies |
| `MAX_PLUGIN_REQUEST_BODY_BYTES` | 64 MiB | Maximal deklarierbares Plugin-Request-Body-Limit |
| OpenAPI-Example-Limit | 128 KiB | Maximale Größe eines Beispiels |

Ein Plugin-Body-Limit muss im zugelassenen Bereich liegen; zu große Requests werden mit `413` abgewiesen. Ein Content-Type, der nicht dem Endpoint-Descriptor entspricht, wird vor dem Plugin-Aufruf abgewiesen.

## 5. Request-Lifecycle

Der Ablauf eines dynamischen Plugin-Requests:

1. Rocket löst die aus Manifest-Methode und -Pfad erzeugte Route auf.
2. `AuthorizeToken` authentifiziert den Request und erzeugt den authentifizierten Benutzerkontext. Browser-Cookie und Provider-Tokens bleiben in `UserApi`.
3. Die Route prüft deklarierten Content-Type und Body-Grenze. Das Plugin erhält Raw-Body-Bytes nur innerhalb des deklarierten Limits.
4. Die Route erstellt `PluginPrincipal` und `PluginEndpointRequest` aus Authentifizierungskontext und HTTP-Metadaten.
5. Das API-Dispatch-Gate versucht vor dem Start eines Blocking-Tasks ein Permit zu erwerben. Bei voller Kapazität wird sofort abgewiesen, anstatt einen Task zu erzeugen, der nur auf Kapazität wartet.
6. Der Blocking-Dispatch ruft `PluginHostInstance::handle_loaded_endpoint` auf und validiert die Plugin-Response gegen den Descriptor. Dieser Pfad verwendet ausschließlich die beim Startup geladene Registry und startet keine Plugin-Discovery.
7. Die neutrale Response wird in eine Rocket-HTTP-Response übersetzt.

Der Routenadapter liegt in `UserApi/src/RestApi/DynamicApi/mod.rs`. Statische Authentifizierungs- und Routenlogik liegt in `UserApi/src/RestApi/StaticApi/mod.rs` und `UserApi/src/ApiHelper/RequestGuards/`. Auch der interne Prozess-Lookup im Authorization-Guard und Backend-Operationen wie der Dataset-Transfer verwenden `handle_loaded_endpoint`; kein Request-Ausführungspfad startet Plugin-Discovery.

### API-Dispatch-Kapazität versus Runtime-Kapazität

Es gibt zwei getrennte Kapazitätsgrenzen:

- API-Dispatch-Gate: `EZF_API_PLUGIN_DISPATCH_CAPACITY`, Default 32, begrenzt auf 1–4096. Es verhindert übermäßige `spawn_blocking`-Jobs vor dem Plugin-Dispatch.
- Plugin-Runtime-Limits: `PluginRuntimeConfig` (`worker_threads`, `max_concurrent_calls`, `queue_capacity`, Timeouts), im Besitz der `PluginHostInstance`.

Diese Werte sind keine Synonyme. Ein Request kann vom API-Gate zugelassen und anschließend in der Host-Runtime eingereiht oder abgewiesen werden. Umgekehrt kann die API-Admission schon vor dem Erzeugen eines Host-Runtime-Tasks ablehnen.

## 6. Response- und Fehlersemantik

`PluginEndpointResponse` beschreibt Status, Content-Type, Header und Body. Das SDK stellt unter anderem bereit:

- `json(status, value)` für JSON;
- `no_content()` für HTTP 204 mit leerem Body;
- `redirect(location)` für HTTP 303 mit `Location`.

Eine erfolgreiche Plugin-Response muss einen erlaubten 2xx-Status oder 303 verwenden. Bei `204` muss der Body leer sein. Bei anderen Erfolgsresponses muss der Content-Type dem `produces`-Wert des Manifests entsprechen. Plugin-Endpoint-Fehler verwenden einen 4xx-/5xx-Status und den strukturierten `PluginEndpointError`-Vertrag. Das optionale Feld `display_handling` kann dem Frontend eine semantische Darstellungshilfe geben: `severity` ist `info`, `warning` oder `error`; `behavior` ist `transient`, `dismissable` oder `permanent`. Ohne Angabe wird das Feld weggelassen; ältere Error-Payloads ohne dieses Feld bleiben lesbar. Es handelt sich nur um einen Hinweis – Popup-Implementierung, Interaktion, Farben, Icons und Timeout liegen beim Frontend.

Fehler dürfen nicht als HTTP 200 mit `null` oder als Fehlerobjekt in einer erfolgreichen Response transportiert werden. Stattdessen wird ein echter HTTP-Fehlerstatus mit stabilem Fehlercode und Meldungsfeldern verwendet. Die Transportschicht besitzt die HTTP-Statusabbildung; fachliche Plugin-Logik darf nicht von Rocket-Response-Typen abhängen.

## 7. Authentifizierung, Principal und Session-Lifecycle

`UserApi` besitzt OIDC-/Keycloak-Login, Cookie-Policy, Session-Token-Speicherung, Token-Refresh, Authorization-Guards und Logout. Der Plugin-Vertrag erhält einen `PluginPrincipal` mit Identitätsattributen und einer opaken Session-ID, nicht aber Browser-Cookie oder rohes Provider-Token.

`UserApi/src/ApiHelper/SessionContext.rs` bildet die Plugin-Session-ID als SHA-256 über das rohe Session-Token, Base64URL ohne Padding, ab. Sie ist für die Backend-Session stabil, gibt das Ursprungstoken aber nicht preis.

Bei Logout/Session-Ablauf verteilt `PluginHostInstance::notify_session_closed` einen `PluginSessionContext` an geladene Plugins. Plugins können `IPlugin::on_session_closed` implementieren, um sitzungseigene Ressourcen freizugeben. `VariantFilter` nutzt dies zum Löschen seines Session-Caches.

`GET /pluginCatalog` erfordert Authentifizierung und liefert nur Manifeste mit `kind == Domain` und nichtleerer Endpoint-Liste. DataSource-Plugins werden nicht als Frontend-API-Plugins präsentiert.

## 8. Liveness und Readiness

`GET /healthz` ist ein leichtgewichtiger Liveness-Endpoint und liefert `ok`. Er beweist nicht, dass Plugins oder Datenbank bereit sind.

`GET /readyz` ist das vollständige Readiness-Signal. Es verwendet den unveränderlichen Snapshot der aktiven Domain-API aus dem PluginHost. Es liefert HTTP `503`, solange Shutdown läuft, das aktive API-Registry leer oder inkonsistent ist, ein Endpoint-besitzendes Domain-Plugin nicht gesund ist oder die Datenbankprobe scheitert. Wenn die API-Komposition gültig ist, ruft Readiness `PluginHostInstance::check_database_readiness` auf. Diese Methode führt `SELECT 1` über die ausgewählte DataSource aus und verlangt genau eine Zeile.

Die Datenbankverbindung ist absichtlich keine harte Startup-Bedingung. Die DataSource muss beim Start ladbar und eindeutig sein; SQL Server kann aber später erreichbar werden. `/readyz` bleibt bis zum erfolgreichen Live-Query auf `503`.

Die Readiness-Response enthält `status`, `api_registry` (`ok`, `empty` oder `inconsistent`), die aktiven API-Endpoints mit ihrem Plugin-Eigentümer, fehlende Route-Index-Registrierungen, nicht gesunde aktive Domain-Plugins und den Datenbankstatus. Ein Plugin, dessen Laden vor Annahme des Manifests scheitert, gehört nicht zum aktiven Snapshot; dieser separate Fall wird über die Required-/Optional-Load-Policy behandelt. `/healthz` darf nicht als Readiness-Probe verwendet werden.

## 9. OpenAPI

Der Plugin-Katalog erzeugt dynamische OpenAPI-Operationen aus Endpoint-Descriptors. Route-Metadaten liegen damit im selben Manifest, das der Host validiert. Die API ergänzt statische OpenAPI-beschriebene Endpoints wie `getLoginUrl` und `persistLogFromUi` und fügt anschließend die Plugin-Routen hinzu. Query-Parameter namens `query` werden bei Bedarf im erzeugten OpenAPI-Dokument als multiline markiert.

Swagger UI ist optional; Route- und OpenAPI-Erzeugung sind in `UserApi/src/ApiHelper/ApiStartUp.rs` implementiert. Eine Änderung am Plugin-Descriptor aktualisiert die dokumentierte API-Oberfläche automatisch. Dynamische Plugin-Operationen sollen nicht zusätzlich in einer unabhängigen statischen Datei gepflegt werden.

## 10. Aktuelle Plugin-API-Oberfläche

| Plugin | Art | Aktuelle Routen |
|---|---|---|
| `PatientMaster` | Domain | `GET /getTableRowCount`, `GET /getPatientList`, `POST /persistPatient` |
| `ProcessTracker` | Domain | `GET /getTreeByProcessId`, `GET /getTreeByProcessValueId`, `GET /getProcessListById`, `GET /getProcessById`, `GET /getFormById`, `GET /getRecursiveFormById`, `GET /getFieldExtension`, `GET /getViewByProcessIdRowCount`, `GET /getViewByProcessId`, `POST /persistProcessTemplate`, `POST /persistProcessForm`, `POST /persistRecursiveProcessForm`, `GET /exportDataset`, `POST /importDataset` |
| `VariantFilter` | Domain | `GET /getSnvState`, `GET /getSnvTable`, `POST /filterSnvData`, `POST /loadSnvData` |
| `MolgenDB` | DataSource | Keine REST-Endpoints |

Die Tabelle beschreibt die aktuell eingecheckten Plugin-Manifeste. Die Zuordnung wird nicht aus einer alten statischen Route-Tabelle abgeleitet.


`GET /getTreeByProcessId` erwartet als `pid` eine Prozessdefinitions-UUID und unterstützt optional `includeInactives` (Standard `false`), um jeweils den neuesten Stand der Prozess-, Formular- und Felddefinitionen sowie ihrer Beziehungen auch dann einzubeziehen, wenn diese inaktiv sind. Jeder Eintrag in `form_fields` gibt das `active`-Flag der Felddefinition aus und enthält für Enum-Felder die nach Position sortierten `enum_options` (`id`, `option`, `position` und `active`). Bei `includeInactives=true` wird jeweils die neueste Version einer Enum-Option auch dann ausgegeben, wenn sie inaktiv ist; andernfalls werden aktive Optionen ausgegeben. Bei Feldern vom Typ `form` wird `field_type` weggelassen; die Beziehung wird durch `child_form_id` und `child_forms` dargestellt. Die Schlüssel `form_value_id` und `parent_form_value_id` werden in Template-Responses vollständig weggelassen, da sie zu konkreten Patienteninstanzen gehören. `GET /getTreeByProcessValueId` erwartet als `pid` eine Prozesswert-UUID und liefert ein einzelnes JSON-Objekt für genau diese Prozessinstanz mit `process_id`, `process_value_id`, `process_name` und `current_step`. Das Objekt enthält `active` für die konkrete Prozessinstanz; das Aktiv-Flag der Prozessdefinition wird nicht ausgegeben. Wurzel- und Unterformulare enthalten das `active`-Flag ihrer Formulardefinition; jedes ausgegebene `form_fields`-Element enthält das `active`-Flag der Felddefinition, und ausgegebene Feldoptionen enthalten ebenfalls `active`. Wurzelformulare enthalten `form_id`, `form_label`, `form_position` und ihre konkrete `form_value_id`. Ein Formular enthält `form_fields` nur dann, wenn es mindestens ein tatsächlich instanziiertes Unterformular besitzt; die Unterformulare werden unter dem zugehörigen Feld verschachtelt und folgen rekursiv derselben Regel. Jede `child_forms`-Liste wird anhand des `created_at`-Zeitstempels der jeweiligen Formularinstanz absteigend sortiert (neueste zuerst). Formulare ohne Unterformularinstanzen bleiben flach und enthalten kein `form_fields`. Unterformulare enthalten ihre eigene `form_value_id` und die direkte `parent_form_value_id`; bei Wurzelformularen entfällt der Parent-Schlüssel. Unbekannte Prozesswert-UUIDs führen zu HTTP 404. Die Routen besitzen getrennte Verträge; ein Query-Parameter `template` wird nicht verwendet.

## 11. Tests und Source of Truth

Nützliche aktuelle Testziele und Befehle:

```bash
cargo test -p UserApi
cargo test -p PluginHost --test dynamic_library_loader -- --test-threads=1
cargo test -p PluginWorker --test process_executor_integration -- --test-threads=1
cargo test -p PluginTestHost
```

Testnamen und -ziele können sich ändern; maßgeblich sind die Testmodule im Quellcode. API-Integrationstests decken unter anderem öffentliche Liveness-/Readiness-Routen, authentifizierten Katalog, dynamische Route-Verträge und Component-Test-Auth ab.

Primäre Quellcode-Referenzen:

- `UserApi/src/ApiHelper/ApiStartUp.rs` – Plugin-Laden, erforderliche Endpoints und Route-Erzeugung.
- `UserApi/src/ApiHelper/AppState.rs` – injizierter Zustand und API-Dispatch-Gate.
- `UserApi/src/RestApi/DynamicApi/mod.rs` – dynamischer Routenadapter.
- `UserApi/src/RestApi/StaticApi/mod.rs` – statische Routen und Readiness.
- `UserApi/src/ApiHelper/RequestGuards/` – Authentifizierungs-/Session-Policy.
- `Plugin-Platform/Plugin-SDK/PluginContracts/src/ApiContract.rs` – Manifest, Endpoint-Request/Response und Fehler.
- `Plugin-Platform/PluginHost/src/PluginHostInstance/` – explizite Runtime-Instanz, Katalog und Lifecycle.
- `Plugins/*/src/Api/` – aktuelle Plugin-Manifeste und Endpoint-Handler.
