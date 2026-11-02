# Architektur der statischen und dynamischen REST-API

[Projekt-README](../README_DE.md) · [English version](REST_API_ARCHITECTURE.md)

**Projektstand:** EZF-Backend 3.5.0
**Geltungsbereich:** Rocket-Startup, statische Routen in `UserApi`, dynamische Plugin-Routen, Pluginvertrag, Authentifizierung und Autorisierung, OpenAPI/Swagger sowie die Erstellung neuer Endpunkte.

> [!IMPORTANT]
> Der aktuelle Quellstand verwendet `PLUGIN_CONTRACT_VERSION = 8`, den Konstruktor `InstantiateV2`, deklarative Querymetadaten und den generischen Lebenszyklus-Callback `IPlugin::on_session_closed()`. Host und Pluginbibliotheken müssen gemeinsam neu gebaut und deployed werden. Die logische Plugin-Vertragsversion (`8`) und die binäre ABI-Version (`2`) sind getrennt. Änderungen am JSON-Vertrag erfordern eine neue logische Vertragsversion; Änderungen am C-kompatiblen Layout oder an der Aufrufkonvention erfordern eine neue ABI-Version und ein neues Konstruktorsymbol. Bibliotheken, die nur den alten Konstruktor exportieren, werden abgewiesen.

## 1. Zweck und Architekturprinzipien

EZF-Backend kombiniert zwei Arten von REST-Endpunkten:

- **Statische Endpunkte** werden zur Compilezeit in `UserApi` definiert. Sie gehören zur Plattform, zum Login-/Sessionverfahren oder zu Plattformdiensten wie UI-Logging.
- **Dynamische Endpunkte** werden von fachlichen Plugins über ein frameworkneutrales Manifest beschrieben und verarbeitet. `UserApi` erzeugt daraus beim Start Rocket-Routen und ergänzt die zentrale OpenAPI-Spezifikation. `PatientMaster` ist Eigentümer der Patienten-Stammdaten-Endpunkte.

Die wichtigste Trennlinie lautet:

```text
Das Plugin beschreibt und verarbeitet die Fachfunktion.
UserApi veröffentlicht, authentifiziert und autorisiert den HTTP-Endpunkt.
```

Daraus folgen fünf verbindliche Regeln:

1. `UserApi` bleibt alleiniger Eigentümer von Rocket, HTTP, CORS, OpenAPI, Swagger, Login, Session und Autorisierung.
2. Plugins geben keine `rocket::Route`-Objekte zurück und hängen nicht von `UserApi` ab.
3. Ein fachliches Plugin exportiert `PluginManifest`, `PluginEndpointDescriptor` und `handle_endpoint()`.
4. Der `PluginManager` lädt API-Plugins vor dem Rocket-Start und erstellt einen validierten `PluginCatalog`.
5. `PatientMaster` ist der fachliche Eigentümer der Patientenlisten-, Zähl- und Persistenzlogik. Diese Endpunkte sind dynamische Plugin-Endpunkte; `UserApi` bleibt die HTTP-/Security-Veröffentlichungsgrenze.

## 2. Komponentenübersicht

```mermaid
flowchart TB
    BackendSrv["BackendSrv\nProzessstart und CLI"]
    Config["ApplicationConfig::MainConfig\nDeployment, OIDC, CORS, Autorisierung"]
    PluginManager["PluginManager\nBibliotheken und Lifecycle"]
    Catalog["PluginCatalog\nEndpunkte"]

    UserApi["UserApi\nRocket und Sicherheitsgrenze"]
    StaticApi["Statische API\nLogin, Session, UI-Logging"]
    RouteFactory["PluginRouteFactory\nManifest → Rocket/OpenAPI"]
    Auth["AuthorizeToken\nSession und UMA"]
    Swagger["OpenAPI + Swagger UI"]

    PatientMaster["PatientMaster\nfachliche Patienten-Stammdaten"]
    ProcessTracker["ProcessTracker\nfachliche Prozess-API"]
    VariantFilter["VariantFilter\nSNV-API"]
    Panels["Panels\naktuell ohne öffentliche API"]
    MolgenDB["MolgenDB\nDatenquelle"]
    Onkostar["Onkostar\nDatenquelle"]

    BackendSrv --> Config
    BackendSrv --> PluginManager
    PluginManager --> Catalog
    PluginManager --> ProcessTracker
    PluginManager --> VariantFilter
    PluginManager --> Panels
    PluginManager --> MolgenDB
    PluginManager --> Onkostar

    BackendSrv --> UserApi
    Catalog --> RouteFactory
    UserApi --> StaticApi
    UserApi --> RouteFactory
    UserApi --> Auth
    UserApi --> Swagger

    RouteFactory --> PatientMaster
    RouteFactory --> ProcessTracker
    RouteFactory --> VariantFilter
    PatientMaster --> MolgenDB
    ProcessTracker --> MolgenDB
    VariantFilter --> MolgenDB
```

### Verantwortlichkeiten

| Komponente           | Verantwortung                                                                                        |
| -------------------- | ---------------------------------------------------------------------------------------------------- |
| `BackendSrv`         | Prozessstart, CLI, Konfiguration, Start von `UserApi`                                                |
| `UserApi`            | Rocket-Instanz, Mountpunkte, Login, Sessions, Request Guards, CORS, OpenAPI, Swagger, HTTP-Antworten |
| `StaticApi/mod.rs`   | statische Plattform-Handler, Swagger-Assets und Login-/Sessionrouten                                 |
| `ApiStartUp.rs`      | Plugin-Vorladen, Katalogübernahme, Routen- und OpenAPI-Erzeugung, Rocket-Launch                      |
| `PluginRouteFactory` | Übersetzung von Plugin-Endpunktbeschreibungen in Rocket-Routen und OpenAPI-Operationen               |
| `PluginManager`      | Bibliotheken suchen, laden, initialisieren, halten und entladen; Katalog neu aufbauen                |
| `PluginCatalog`      | Eindeutige Zuordnung von Funktionen und `(Methode, Pfad)` zu Plugins                                 |
| Fachplugin           | Manifest, Query-/Body-Validierung, fachlicher Dispatcher und Antwort                                 |
| Datenbankplugin      | Persistenz und Datenzugriff; normalerweise keine öffentliche REST-API                                |

## 3. Eigentum der Endpunkte

### 3.1 Statische Plattform-, Login- und Sessionrouten

Diese Routen bleiben im statischen Modul `UserApi`:

| Methode   | Pfad               | Mountpunkt         | Zweck                                                                   |
| --------- | ------------------ | ------------------ | ----------------------------------------------------------------------- |
| `GET`     | `/login`           | Server-Root        | Start des OIDC Authorization Code Flow                                  |
| `GET`     | `/redirect`        | Server-Root        | OIDC-Callback, State-Prüfung und Tokenaustausch                         |
| `GET`     | `/logout`          | Server-Root        | Redirect nach dem Logout                                                |
| `GET`     | `/isAuthenticated` | Server-Root        | Prüfung der bestehenden Session                                         |
| `GET`     | `/getLoginUrl`     | `baseUrlExtension` | Rückgabe der Login-URL; aktuell aus OpenAPI ausgeschlossen              |
| `GET`     | `/getLogoutUrl`    | `baseUrlExtension` | Provider-Logout-URL                                                     |
| `GET`     | `/getlogout`       | `baseUrlExtension` | Backend-Session und Cookie entfernen                                    |
| `GET`     | `/version`         | `baseUrlExtension` | Backend-Version                                                         |
| `GET`     | `/pluginCatalog`   | `baseUrlExtension` | Manifeste von Domain-Plugins mit mindestens einem deklarierten Endpunkt |
| `OPTIONS` | `/<_..>`           | Server-Root        | CORS-Preflight                                                          |
| `GET`     | `/openapi.json`    | `baseUrlExtension` | Zusammengeführte OpenAPI-Spezifikation                                  |
| `GET`     | `/docs`            | `baseUrlExtension` | Swagger UI                                                              |

Login, Keycloak-/LDAP-Vermittlung, JWKS-Prüfung, Token-Refresh, Session-Cookies und UMA bleiben vollständig in `UserApi`.

Der Pluginkatalog-Endpunkt liefert ausschließlich Manifeste vom Typ `Domain`, die mindestens einen Endpunkt deklarieren. Datenquellen-Plugins und Domain-Plugins ohne Endpunkte werden für diese HTTP-Antwort herausgefiltert; der Katalog der Factory selbst wird nicht verändert. Die Route ist statisch reserviert und kann nicht durch Plugin-Routen überschrieben werden.

### 3.2 Fachendpunkte von PatientMaster

`PatientMaster` besitzt die fachliche Logik für Patienten-Stammdaten und veröffentlicht diese Endpunkte über sein Plugin-Manifest:

| Methode | Pfad                | Eigentümer      | Verantwortung                                    |
| ------- | ------------------- | --------------- | ------------------------------------------------ |
| `GET`   | `/getTableRowCount` | `PatientMaster` | Gefilterte Anzahl sichtbarer Patienten           |
| `GET`   | `/getPatientList`   | `PatientMaster` | Gefilterte Patientenliste und Identifier-Mapping |
| `POST`  | `/persistPatient`   | `PatientMaster` | Persistenz von Patienten                         |

Diese Endpunkte sind beim API-Start erforderlich. Fehlt das `PatientMaster`-Plugin oder registriert es die erforderlichen Pfade nicht, schlägt der API-Start geschlossen fehl. Sie werden nicht als statische Handler in `UserApi` implementiert.

`POST /persistLogFromUi` bleibt ein statischer Plattform-Endpunkt und wird von `StaticApi::persistLogFromUi` verarbeitet.

### 3.3 Weitere dynamische Fachendpunkte

`ProcessTracker` exportiert derzeit:

```text
GET  /getProcessListById
GET  /getProcessById
GET  /getFormById
GET  /getRecursiveFormById
GET  /getFieldExtension
GET  /getViewByProcessIdRowCount
GET  /getViewByProcessId
POST /persistProcessTemplate
POST /persistProcessForm
POST /persistRecursiveProcessForm
```

`VariantFilter` exportiert:

```text
POST /loadSnvData
GET  /getSnvCache
POST /filterSnvData
```

`POST /filterSnvData` akzeptiert den typisierten `FilterSettings`-Vertrag aus
[`guides/variant-filter-contract.md`](guides/variant-filter-contract.md) und
liefert eine vollständige gefilterte Teilmenge des SNV-Caches der aktuellen Session.

`Panels`, `MolgenDB` und `Onkostar` exportieren aktuell keine öffentliche REST-API. Datenbankplugins bleiben Infrastruktur und sollen keine Datenbankdetails als HTTP-Vertrag veröffentlichen.

## 4. Startup-Sequenz

```mermaid
sequenceDiagram
    participant Main as BackendSrv
    participant Config as MainConfig-Wert
    participant PM as PluginManager
    participant PL as Dynamische Plugins
    participant CAT as PluginCatalog
    participant API as UserApi
    participant Rocket

    Main->>Config: Konfigurationswert laden
    Main->>API: startApi(swagger, AppState(config))
    API->>PM: load_plugins_with_policy(plugin_root)
    PM->>PL: Bibliothek öffnen
    PM->>PL: InstantiateV2()
    PM->>PL: on_load()
    PM->>PL: manifest()
    PM->>CAT: Manifeste validieren und katalogisieren
    CAT-->>API: plugin_catalog()
    API->>API: statische Routen + statische OpenAPI erzeugen
    API->>API: Plugin-OpenAPI ergänzen
    API->>API: Queryparameter als multiline markieren
    API->>API: Plugin-Routen erzeugen
    API->>Rocket: statische und dynamische Routen mounten
    API->>Rocket: CORS, OIDC-State und Swagger konfigurieren
    Rocket-->>Main: Server läuft
```

Der aktuelle Ablauf in `ApiStartUp.rs` ist:

1. Rocket-Konfiguration über `Config::figment()` laden.
2. Hauptkonfiguration lesen.
3. Pluginverzeichnis über die explizite `PluginHostInstance` mit `load_plugins_with_policy()` scannen; der Rückgabewert enthält Load-Report und Pflicht-/Optional-Fehler.
4. Den vollständig validierten `PluginCatalog` übernehmen.
5. Mit `openapi_get_routes_spec!` statische Routen und die statische OpenAPI-Spezifikation erzeugen.
6. Statische Metadaten ergänzen.
7. Dynamische Plugin-Operationen in dieselbe OpenAPI-Spezifikation einfügen.
8. Die zusammengeführten Queryparameter als multiline markieren.
9. Dynamische Rocket-Routen aus dem Katalog erzeugen.
10. Eine einzige `/openapi.json`-Route erzeugen.
11. Alle Routen unter `baseUrlExtension` mounten; Loginrouten bleiben am Server-Root.
12. Swagger UI und CORS anbinden.
13. Rocket starten.

### Plugin-Ladevorgang

Der `PluginManager` sucht plattformspezifisch nach:

```text
Linux:   *.so
macOS:   *.dylib
Windows: *.dll
```

Beim Laden werden Konstruktor, `on_load()`, Laufzeitname und Manifest geprüft. Der `libloading::Library`-Handle wird zusammen mit dem Pluginobjekt gehalten, damit die Bibliothek nicht entladen wird, solange VTable oder Pluginmethoden noch verwendet werden.

## 5. Request-Fluss der PatientMaster-Endpunkte

```mermaid
sequenceDiagram
    participant Client
    participant Rocket
    participant Guard as AuthorizeToken
    participant Dynamic as PluginEndpointHandler
    participant Host as PluginHostInstance
    participant PM as PatientMaster
    participant DB as MolgenDB-Capability

    Client->>Rocket: HTTP-Request an Patienten-Endpunkt
    Rocket->>Dynamic: Dynamischen Endpunkt dispatchen
    Dynamic->>Guard: Session und Berechtigung prüfen
    Guard-->>Dynamic: Authentifizierter Principal
    Dynamic->>Host: handle_endpoint(request)
    Host->>PM: Plugin-ABI aufrufen
    PM->>PM: Query/Body validieren und Fachregeln anwenden
    PM->>DB: DatabaseContracts Query/Execute
    DB-->>PM: Neutrales Datenbankergebnis
    PM-->>Host: PatientMaster-Antwort
    Host-->>Dynamic: Endpunktantwort
    Dynamic-->>Client: HTTP-Antwort
```

Statische Handler verwenden Rocket-Typen direkt für plattformeigene Endpunkte. Patienten-Endpunkte verwenden dagegen den frameworkneutralen Vertrag `PluginEndpointRequest`/`PluginEndpointResponse`; Query-Validierung, Filterinterpretation, SQL und Ergebnis-Mapping gehören zu `PatientMaster`.

## 6. Request-Fluss dynamischer Endpunkte

```mermaid
sequenceDiagram
    participant Client
    participant Rocket
    participant Dynamic as PluginEndpointHandler
    participant Guard as AuthorizeToken
    participant Host as PluginHostInstance
    participant Plugin

    Client->>Rocket: Request auf Pluginpfad
    Rocket->>Dynamic: generischer Handler
    Dynamic->>Guard: Session und UMA prüfen
    Guard-->>Dynamic: AuthenticateToken
    Dynamic->>Dynamic: Content-Type und Body-Limit prüfen
    Dynamic->>Dynamic: PluginPrincipal und PluginEndpointRequest erzeugen
    Dynamic->>Host: handle_endpoint(request)
    Host->>Plugin: IPlugin::handle_endpoint(request)
    Plugin-->>Host: PluginEndpointResponse / PluginEndpointError
    Host-->>Dynamic: Ergebnis
    Dynamic->>Dynamic: Status, Content-Type und Header validieren
    Dynamic-->>Client: Rocket Response
```

Der generische Handler übergibt dem Plugin nur einen bereinigten Kontext:

```rust
pub struct PluginEndpointRequest {
    pub endpoint_id: String,
    pub method: PluginHttpMethod,
    pub raw_path: String,
    pub base_path: String,
    pub raw_query: Option<String>,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
    pub principal: PluginPrincipal,
}
```

Der `PluginPrincipal` enthält Benutzer-ID, Anzeigenamen, Gruppen und eine undurchsichtige, aus dem Sessioncookie abgeleitete ID. JWTs, Keycloak-Secrets, LDAP-Token und der rohe Cookieinhalt werden nicht an Plugins weitergegeben.

## 7. Pluginvertrag

### 7.1 `IPlugin`

Der fachliche Vertrag bleibt frameworkneutral:

```rust
pub trait IPlugin: Send + Sync + 'static {
    fn manifest(&self) -> PluginManifest;

    fn handle_endpoint(
        &self,
        request: PluginEndpointRequest,
        cancellation: &PluginCancellation,
    ) -> Result<PluginEndpointResponse, PluginEndpointError>;

    fn name(&self) -> String;
    fn to_box(&self) -> Box<dyn IPlugin>;
    fn on_load(&mut self) -> bool;
    fn on_unload(&mut self, cancellation: &PluginCancellation) -> bool;

    fn on_session_closed(
        &self,
        context: &PluginSessionContext,
        cancellation: &PluginCancellation,
    ) -> Result<(), PluginLifecycleError> {
        Ok(())
    }

    // Bestehender protokollbasierter Domainvertrag:
    fn buildProtocol(&mut self, function: &str, params: &str) -> Protocol;
    fn domainSetup(&mut self, path: Option<&str>, protocol: &Protocol);
    fn getDomain(&mut self) -> &mut dyn IDomain;
}
```

### 7.2 Manifest und Katalog

```rust
pub struct PluginManifest {
    pub contract_version: u32,
    pub name: String,
    pub version: String,
    pub kind: PluginKind,
    pub endpoints: Vec<PluginEndpointDescriptor>,
}
```

Der Katalog lehnt unter anderem ab:

- inkompatible Vertragsversionen,
- leere oder ungültige Plugin-, Funktions- und Endpunktnamen,
- doppelte Plugin- oder Funktionsnamen,
- doppelte Kombinationen aus HTTP-Methode und normalisiertem Pfad,
- reservierte statische Pfade,
- Querystrings, Fragmente, dynamische Segmente und Traversalteile im Pluginpfad,
- ungültige Media Types,
- unbeschränkte Request-Bodies,
- Request-Bodies bei `GET` und `DELETE`.

### 7.3 Queryparameter in Vertragsversion 5

Dynamische Rocket-Routen besitzen keine typisierte Handler-Signatur wie `query: Option<String>`. Deshalb muss das Plugin Queryparameter explizit deklarieren:

```rust
pub struct PluginQueryParameterDescriptor {
    pub name: String,
    pub required: bool,
    pub description: Option<String>,
    pub example: Option<String>,
    pub multiline: bool,
}

pub struct PluginEndpointDescriptor {
    // ...
    pub query_parameters: Vec<PluginQueryParameterDescriptor>,
    // ...
}
```

Diese Metadaten sind Bestandteil des aktuellen Pluginvertrags und werden in jedem Pluginmanifest serialisiert. `PluginRouteFactory` erzeugt daraus echte OpenAPI-`Parameter`; der generische Rocket-Handler liest zur Laufzeit weiterhin die rohe Request-URI. Host und jede dynamische Bibliothek müssen Vertragsversion 8 verwenden und `InstantiateV2` exportieren beziehungsweise laden.

### 7.4 Request-Body-Beispiele für dynamische POST-Endpunkte

Statische `Json<T>`-Handler leiten ihr Request-Schema aus Rust-Typen ab. Dynamische Handler besitzen keine typisierte Rocket-Signatur. Deshalb deklariert ein Plugin die Request-Body-Dokumentation und ein konkretes Swagger-Beispiel im Manifest:

```rust
pub struct PluginRequestBodyDescriptor {
    pub description: Option<String>,
    pub example: Option<serde_json::Value>,
}

pub struct PluginEndpointDescriptor {
    // ...
    pub request_body: Option<PluginRequestBodyDescriptor>,
    // ...
}
```

Ein JSON-Endpunkt ergänzt die Metadaten über die Builder-API:

```rust
post(
    "Variant filtering",
    "load-snv-data",
    "/loadSnvData",
    "Loads SNV data into the session-related plugin cache",
    None,
)
.request_body_description(
    "Eine oder mehrere eindeutige Patienten-UUIDs",
)
.request_body_example(serde_json::json!({
    "patient_ids": [
        "00000000-0000-0000-0000-000000000001"
    ]
}));
```

`PluginRouteFactory` schreibt den Wert nach `requestBody.content[media-type].example`. Swagger UI zeigt damit dasselbe strukturierte Beispiel an und verwendet es zur Vorbelegung von **Try it out**. Das Beispiel dient ausschließlich der Dokumentation; der Plugin-Handler bleibt für Deserialisierung und Validierung des Bodys verantwortlich. Die Katalogvalidierung lehnt Null-Beispiele, Beispiele ohne endlichen Body-Vertrag und serialisierte Beispiele über 128 KiB ab.

Da `request_body` das gemeinsame Descriptor-Layout verändert, wurde diese Erweiterung ursprünglich mit Vertragsversion 5 eingeführt. Der logische Pluginvertrag ist weiterhin Version 8; die binäre ABI ist Version 2 und erfordert den passenden Neuaufbau von Host und Plugins mit `InstantiateV2`.

### 7.5 Session-Lebenszyklus-Callbacks

Sessionbezogener Pluginzustand wird über einen generischen Lebenszyklus-Callback freigegeben und nicht mehr über einen pluginspezifischen Helfer in `UserApi`:

```rust
pub struct PluginSessionContext {
    pub session_id: String,
}

fn on_session_closed(
    &mut self,
    context: &PluginSessionContext,
) -> Result<(), PluginLifecycleError>;
```

Nur die statische API darf den rohen `sid_token` lesen. `UserApi::ApiHelper::SessionContext` hasht dieses Token in denselben undurchsichtigen Identifier, der über `PluginPrincipal.session_id` bereitgestellt wird, und ruft anschließend `plugin_host.notify_session_closed(&context)` auf. Die explizit verwaltete `PluginHostInstance` benachrichtigt alle in dieser Instanz geladenen Plugins und sammelt deren Fehler unabhängig voneinander. Plugins ohne sessionbezogenen Zustand verwenden die standardmäßige No-op-Implementierung. `VariantFilter` überschreibt den Callback und entfernt seinen eigenen SNV-Datensatz, das aktive Ladeticket und den Generationszähler aus `shared_snv_cache()`.

```mermaid
sequenceDiagram
    participant AM as AuthenticateManager
    participant SC as SessionContext
    participant Host as PluginHostInstance
    participant VF as VariantFilter
    participant Cache as SNV-Cache

    AM->>AM: sid_token-Session entfernen oder verfallen lassen
    AM->>SC: notify_plugins_session_closed(rohes Token)
    SC->>SC: SHA-256 + URL-sicheres Base64
    SC->>Host: notify_session_closed(opake Session-ID)
    Host->>VF: IPlugin::on_session_closed(context)
    VF->>Cache: clear(context.session_id)
```

Die Benachrichtigung ist Best-effort: Ein Pluginfehler oder Panic wird gemeldet und protokolliert, kann aber eine abgelaufene oder explizit entfernte Backend-Session nicht am Verwerfen hindern. Der Callback wurde mit Vertragsversion 4 eingeführt; die Request-Body-Descriptor-Erweiterung mit Vertragsversion 5. Der aktuelle logische Pluginvertrag ist Version 8, da der Host-Service-Logging-Bridge zum Konstruktionsvertrag gehört, weshalb Host und alle Plugins den passenden ABI-v2-Konstruktor `InstantiateV2` verwenden müssen.

## 8. OpenAPI- und Swagger-Pipeline

```mermaid
flowchart LR
    StaticRoutes["openapi_get_routes_spec!\nstatische Rocket-Routen"]
    StaticSpec["statische OpenAPI"]
    StaticMeta["extend_static_openapi\nSummary und Beschreibung"]
    PluginCatalog["PluginCatalog"]
    PluginSpec["PluginRouteFactory::extend_openapi"]
    QueryMeta["Queryparameter + multiline"]
    BodyExamples["dynamische POST-Request-Beispiele"]
    FinalSpec["gemeinsame OpenAPI"]
    JsonRoute["get_openapi_route\n/openapi.json"]
    Swagger["Swagger UI"]

    StaticRoutes --> StaticSpec
    StaticSpec --> StaticMeta
    StaticMeta --> PluginSpec
    PluginCatalog --> PluginSpec
    PluginSpec --> QueryMeta
    QueryMeta --> BodyExamples
    BodyExamples --> FinalSpec
    FinalSpec --> JsonRoute
    JsonRoute --> Swagger
```

### Wichtige Regeln

- Es wird **eine** OpenAPI-Spezifikation veröffentlicht.
- `openapi_get_routes_spec!` liefert statische Routen und ein veränderbares `OpenApi`-Objekt.
- Pluginoperationen werden direkt über Okapi-Typen in `spec.paths` eingefügt.
- Dynamische POST-Beispiele werden aus `PluginRequestBodyDescriptor.example` in den Request-Media-Type übernommen.
- Das vollständige Dokument darf nicht über `serde_json::Value` serialisiert und wieder deserialisiert werden; das kann bei abgeflachten Okapi-Maps doppelte Response-Schlüssel erzeugen.
- `get_openapi_route()` wird erst nach allen Erweiterungen aufgerufen.
- `openapi_spec.servers` enthält den normalisierten `baseUrlExtension`-Pfad.

### Mehrzeilige Queryeingabe

Das Projekt markiert String-Queryparameter namens `query` mit:

```yaml
type: string
format: multiline
```

`swagger-initializer.js` registriert dafür die Komponente `JsonSchema_string_multiline`; `swagger-index.css` stellt das Feld als breite, vertikal skalierbare `textarea` dar.

Damit dies für dynamische Routen funktioniert, muss die OpenAPI-Operation zunächst einen echten Parameter unter `Operation.parameters` enthalten. Eine Summary oder Description allein erzeugt kein Swagger-Eingabefeld.

Beim Ersetzen der eingebetteten Swagger-Dateien werden die von `make_swagger_ui()` gelieferten Routen `/index.css` und `/swagger-initializer.js` aus dem Routenvektor entfernt und durch die projektspezifischen Varianten ersetzt. So entstehen keine Rocket-Routenkollisionen.

## 9. Einen statischen Endpunkt erstellen

Ein Endpunkt ist statisch, wenn er zur Plattform oder zum Login-/Sessionverfahren gehört. Endpunkte für Patienten-Stammdaten gehören zum dynamischen Domain-Plugin `PatientMaster`.

### Schritt 1: Request- und Responsemodelle definieren

Für JSON-Bodies werden serialisierbare und schematisierbare Typen verwendet:

```rust
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ExampleRequest {
    pub value: String,
}
```

Für mehrere Queryfelder ist ein eigener `FromForm`-Typ vorzuziehen:

```rust
#[derive(Debug, rocket::form::FromForm, schemars::JsonSchema)]
pub struct ExampleQuery {
    /// Serialisierte fachliche Filterparameter.
    pub query: Option<String>,
}
```

### Schritt 2: Fachlogik aus dem Rocket-Handler auslagern

Die Route sollte nur Transport, Authentifizierung und Typkonvertierung übernehmen. Kleine Transport-Helfer können privat in `StaticApi` verbleiben; wiederverwendbare Anwendungs- und Fachlogik gehört in den passenden `UseCases`-Application-Service oder die passende Domain-Schicht.

### Schritt 3: Route in `StaticApi/mod.rs` definieren

```rust
/// # Beispieldaten laden
///
/// Liefert Beispieldaten anhand eines optionalen Filters.
#[function_name::named]
#[openapi(
    tag = "Core data",
    operation_id = "getExample"
)]
#[get("/getExample?<query>")]
pub fn getExample(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<ExampleResponse>>, NetworkResponse> {
    let user_id = authenticated_user_id(token.as_ref(), function_name!())?;
    handlers::get_example(&user_id, query)
}
```

Die Rustdoc-Überschrift wird von `rocket_okapi` als Operation-Summary verwendet. `operation_id` ist ein technischer, eindeutiger Bezeichner und wird in Swagger UI nur angezeigt, wenn `display_operation_id` aktiviert ist.

### Schritt 4: Route registrieren

Die Funktion muss in `prepareRocketRoutes()` in das Makro aufgenommen werden:

```rust
let (mut endpoints, mut openapi_spec) =
    openapi_get_routes_spec![settings:
        StaticApi::getLoginUrl,
        StaticApi::persistLogFromUi,
        StaticApi::getExample
    ];
```

Ohne diesen Eintrag wird die Route weder gemountet noch in der statischen OpenAPI-Spezifikation dokumentiert.

### Schritt 5: Parameterbeschreibung ergänzen

Bei einem primitiven `Option<String>` kann die Parameterbeschreibung zentral nachgetragen werden:

```rust
fn set_query_parameter_description(
    spec: &mut OpenApi,
    path: &str,
    parameter_name: &str,
    description: &str,
) -> Result<(), String> {
    let operation = spec.paths
        .get_mut(path)
        .and_then(|item| item.get.as_mut())
        .ok_or_else(|| format!("GET {path} is missing"))?;

    let parameter = operation.parameters
        .iter_mut()
        .find_map(|entry| match entry {
            RefOr::Object(parameter)
                if parameter.location.eq_ignore_ascii_case("query")
                    && parameter.name == parameter_name => Some(parameter),
            _ => None,
        })
        .ok_or_else(|| {
            format!("Query parameter '{parameter_name}' is missing on GET {path}")
        })?;

    parameter.description = Some(description.to_owned());
    Ok(())
}
```

Aufruf nach `openapi_get_routes_spec!` und vor `get_openapi_route()`:

```rust
set_query_parameter_description(
    &mut openapi_spec,
    "/getExample",
    "query",
    "Serialisierte Filter- und Pagingparameter.",
)?;
```

### Schritt 6: Multiline-Format anwenden

```rust
mark_query_parameters_as_multiline(
    &mut openapi_spec,
    "query",
)?;
```

Die Funktion kann nur bereits vorhandene Queryparameter markieren.

### Schritt 7: Sicherheits- und Konfigurationslisten pflegen

- Pfad in der Keycloak-/UMA-Autorisierungskonfiguration klassifizieren.
- Falls der Pfad dauerhaft statisch bleiben muss, in `is_reserved_route()` aufnehmen.
- CORS-Anforderungen und erlaubte HTTP-Methoden prüfen.
- Keine Login-/Sessiondaten an nachgelagerte Fachlogik weitergeben.

### Schritt 8: Tests ergänzen

Mindestens prüfen:

- Route ist mit Rocket Local Client erreichbar.
- Ohne Session wird der Handler nicht ausgeführt.
- `openapi.json` enthält Pfad, Methode, Summary, Querybeschreibung und Schema.
- Ungültige Querywerte liefern den erwarteten Status.
- Der Pfad kann nicht von einem Plugin überschrieben werden.

## 10. Einen dynamischen Plugin-Endpunkt erstellen

Ein Endpunkt ist dynamisch, wenn seine gesamte fachliche Bedeutung einem Plugin gehört und er beim Entfernen des Plugins ebenfalls verschwinden darf.

### Schritt 1: Manifest im Plugin ergänzen

Beispiel für einen GET-Endpunkt mit äußerem `query`-Parameter im Vertrag v3:

```rust
use PluginContracts::ApiContract::{
    PluginEndpointDescriptor,
    PluginQueryParameterDescriptor,
};

let endpoint = PluginEndpointDescriptor::get(
    "get-example",
    "/getExample",
)
.query_parameter(
    PluginQueryParameterDescriptor::required("query")
        .documented("Query: id={exampleId}[&includeDetails=true]")
        .example("id=EXAMPLE_ID&includeDetails=true")
        .multiline(),
)
.documented(
    "Example plugin",
    "Returns one example",
    Some("Loads the example through the plugin domain."),
);
```

POST-Beispiel:

```rust
let endpoint = PluginEndpointDescriptor::post(
    "persist-example",
    "/persistExample",
)
.json_body(2 * 1024 * 1024)
.documented(
    "Example plugin",
    "Persists an example",
    None::<String>,
);
```

### Schritt 2: Endpunkt in das Pluginmanifest aufnehmen

```rust
pub(crate) fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "ExamplePlugin",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain,
    );

    manifest.endpoints = vec![endpoint];
    manifest
}
```

Die Endpoint-Zugehörigkeit wird direkt aus dem HTTP-Vertrag des Manifests aufgelöst; es gibt kein Endpoint-Ownership-Mapping mehr.

### Schritt 3: Dispatcher ergänzen

```rust
pub(crate) fn handle(
    plugin: &mut ExamplePlugin,
    request: PluginEndpointRequest,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-example" => get_example(plugin, &request),
        "persist-example" => persist_example(plugin, &request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}
```

### Schritt 4: Query und Body im Plugin validieren

Der generische Rocket-Handler übergibt den rohen Querystring in `raw_query`. Das aktuelle API-Muster verwendet einen äußeren Parameter `query`, dessen Wert selbst eine fachliche Query enthält:

```text
?query=id%3DEXAMPLE_ID%26includeDetails%3Dtrue
```

Das Plugin dekodiert den äußeren Wert und validiert alle Pflichtfelder selbst. Für JSON gilt:

```rust
let input: ExampleRequest = serde_json::from_slice(&request.body)
    .map_err(|error| {
        PluginEndpointError::bad_request(
            "invalid_example_request",
            "The example request is invalid",
            error.to_string(),
        )
    })?;
```

### Schritt 5: Fachoperation ausführen

Der Handler kann den bestehenden protokollbasierten Domainpfad verwenden:

```text
buildProtocol(function, params)
        ↓
domainSetup(path, protocol)
        ↓
getDomain().apply(user_id)
```

Als Benutzerkennung wird `request.principal.user_id` verwendet. Sessionbezogene Plugins dürfen `request.principal.session_id` als undurchsichtigen Cache-Schlüssel verwenden.

### Schritt 6: Frameworkneutrale Antwort erzeugen

```rust
PluginEndpointResponse::json(200, &result)
```

oder strukturiert fehlschlagen:

```rust
Err(PluginEndpointError::not_found(
    "example_not_found",
    "No example was found",
    "No data exists for the requested identifier",
))
```

Das Plugin setzt keine Rocket-Typen ein. `UserApi` konvertiert die Antwort und validiert Status, Content-Type und erlaubte Header.

### Schritt 7: `IPlugin` verbinden

```rust
fn manifest(&self) -> PluginManifest {
    Api::manifest()
}

fn handle_endpoint(
    &self,
    request: PluginEndpointRequest,
    cancellation: &PluginCancellation,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    Api::handle(self, request)
}
```

Der Constructor bleibt nebenwirkungsarm:

```rust
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(ExamplePlugin::new())
}

declare_plugin!(CreatePlugin);
```

### Schritt 8: ABI und Build aktualisieren

Wird der Pluginvertrag strukturell geändert:

1. `PLUGIN_CONTRACT_VERSION` erhöhen.
2. Konstruktorsymbol passend erhöhen, beispielsweise `InstantiateV7`.
3. Loader auf dasselbe Symbol umstellen.
4. Host und alle Plugins mit identischem Workspace, Toolchain- und Abhängigkeitsstand neu bauen.
5. Alte Bibliotheken aus Deployment- und Pluginverzeichnissen entfernen.

### Schritt 9: Plugin-Dokumentation und Tests ergänzen

Im jeweiligen `README.md` und `README_DE.md` dokumentieren:

- Methode und Pfad,
- Queryparameter,
- Request- und Responseformat,
- Authentifizierungsanforderung,
- fachliche Abhängigkeiten,
- Fehlercodes,
- Body-Limit und Nebenläufigkeit.

## 11. Queryparameter-Konvention

Viele GET-Routen verwenden einen **verschachtelten** Parameter:

```text
äußere HTTP-Query:  query=<kodierter Wert>
innerer Wert:       table=patients&filter=...
```

Beispiel:

```bash
curl --get "$BASE_URL/getProcessById" \
  --data-urlencode 'query=template=false&pid=PROCESS_VALUE_ID' \
  --cookie cookies.txt
```

Swagger UI kodiert den gesamten Wert des äußeren Feldes. Ein unkodiertes inneres `&` kann andernfalls von Client oder Reverse Proxy als zweiter äußerer Parameter interpretiert werden.

### Erforderlich versus optional

- Statische Route: `String` beziehungsweise ein nicht optionales `FromForm`-Feld erzeugt `required: true`; `Option<String>` erzeugt `required: false`.
- Dynamische Route: `PluginQueryParameterDescriptor::required("query")` beziehungsweise `optional("query")` setzt den Wert explizit.

## 12. Sicherheitsgrenze

### Zentral in `UserApi`

- OIDC Authorization Code Flow,
- Keycloak und über Keycloak vermittelte LDAP-/ADFS-Identität,
- JWKS- und JWT-Prüfung,
- Session-Refresh,
- Gruppenprüfung,
- Keycloak-UMA-Autorisierung,
- CORS,
- OpenAPI- und Swagger-Veröffentlichung.

### Vor dem Pluginaufruf

`PluginEndpointHandler` prüft:

1. `AuthorizeToken`,
2. erwarteten Request-Content-Type,
3. konfiguriertes Body-Limit,
4. Body-Lesen und Größenüberschreitung,
5. Erzeugung des bereinigten `PluginPrincipal`.

### Nach dem Pluginaufruf

`UserApi` prüft:

- HTTP-Status liegt im zulässigen Bereich,
- Response-Content-Type entspricht `produces`,
- Headerwerte enthalten keine CR/LF-Zeichen,
- nur erlaubte Header werden übernommen,
- Redirects zeigen nur auf sichere lokale Pfade.

### Autorisierungskonfiguration

Ein dynamischer Pfad wird nicht allein durch sein Manifest freigegeben. Die zentrale Autorisierung bleibt maßgeblich. `WhiteList` bedeutet im aktuellen Modell, dass die UMA-Prüfung nach erfolgreicher Authentifizierung übersprungen wird; es bedeutet nicht automatisch „öffentlich“.

## 13. Bekannte Grenzen und technische Schulden

- Rocket-Routen werden beim Start aufgebaut. Ein später geladenes Plugin kann ohne Prozessneustart keine neue Route in eine bereits gestartete Rocket-Instanz einfügen.
- Pluginpfade sind derzeit statisch; `<path_parameter>` wird absichtlich abgelehnt.
- Dynamische Routen benötigen eine frisch gebaute und gestagete Pluginbibliothek. Der aktuelle Workspace und `make.sh` enthalten `VariantFilter`; bei einem ABI-Upgrade müssen veraltete Bibliotheken in Deployment-Verzeichnissen dennoch entfernt werden.
- Rust-Traitobjekte über eine dynamische Bibliotheksgrenze bilden kein langfristig stabiles ABI. Host und Plugins müssen gemeinsam gebaut werden.
- `PluginHostInstance::handle_endpoint()` hält den hostlokalen Manager-Lock nicht während der Plugin-Ausführung. Nach der Katalog-Auflösung über HTTP-Methode und REST-Pfad wird das konkrete Plugin-Laufzeitobjekt über einen Plugin-spezifischen `Mutex` synchronisiert. Der globale Lock wird damit vor der eigentlichen Fachausführung freigegeben.
- logische Vertragsversion 8 und der ABI-v2-Konstruktor `InstantiateV2` müssen gemeinsam ausgerollt werden; jede spätere ABI-Änderung erfordert das nächste passende Paar.
- `openapi_content()` darf Request-/Response-Bodies nicht pauschal als `format: multiline` markieren. Das Multiline-Format gehört ausschließlich an die dafür deklarierten Queryparameter.
- Dynamische POST-Beispiele dokumentieren repräsentative Payloads, der Host veröffentlicht derzeit jedoch weiterhin ein generisches Request-Body-Schema. Das Manifestbeispiel muss deshalb mit dem tatsächlich deserialisierten Typ synchron gehalten und bei Typänderungen durch einen Deserialisierungstest abgesichert werden.
- Die Autorisierungslisten müssen bei jedem neuen statischen oder dynamischen Endpunkt überprüft werden.

## 14. Teststrategie

### Statische API

```text
StaticApi-Handler
  + Request-Guard-Test
  + Queryvalidierung
  + Handler-/UseCase-Test
  + OpenAPI-Pfad und Parameter
  + Rocket Local Client
```

### Dynamische API

```text
PluginManifest
  + PluginCatalog-Validierung
  + Rocket-Routenerzeugung
  + OpenAPI-Operation und Queryparameter
  + Handlerdispatch
  + Body-/Content-Type-Grenzen
  + Response-Härtung
  + Integration mit realer Pluginbibliothek
```

Empfohlene Befehle:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked --all-targets
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
```

OpenAPI prüfen:

```bash
curl -fsS "$BASE_URL/openapi.json" -o /tmp/ezf-openapi.json
jq '.paths | keys' /tmp/ezf-openapi.json
jq '.paths["/getProcessById"].get.parameters' /tmp/ezf-openapi.json
```

Doppelte JSON-Schlüssel erkennen:

```bash
python3 - /tmp/ezf-openapi.json <<'PY'
import json
import sys


def reject_duplicates(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"Duplicate JSON key: {key}")
        result[key] = value
    return result

with open(sys.argv[1], encoding="utf-8") as source:
    document = json.load(source, object_pairs_hook=reject_duplicates)

print(document["openapi"])
print(len(document.get("paths", {})))
PY
```

## 15. Checklisten

### Neuer statischer Endpunkt

- [ ] Zuständigkeit ist Plattform oder Login/Session; Patienten-Stammdaten werden im `PatientMaster`-Plugin implementiert.
- [ ] Request-/Responsemodell ist definiert.
- [ ] Fachlogik ist aus dem Rocket-Handler ausgelagert.
- [ ] `AuthorizeToken` beziehungsweise der passende statische Guard ist eingebunden.
- [ ] Route ist in `openapi_get_routes_spec!` registriert.
- [ ] Summary, Description, Operation-ID und Querybeschreibung sind vorhanden.
- [ ] Pfad ist bei Bedarf als reservierte Pluginroute eingetragen.
- [ ] Autorisierungskonfiguration ist aktualisiert.
- [ ] OpenAPI- und Integrationstests sind vorhanden.

### Neuer dynamischer Endpunkt

- [ ] Zuständigkeit gehört eindeutig zum Plugin.
- [ ] Endpunkt-ID ist innerhalb des Plugins eindeutig.
- [ ] `(Methode, Pfad)` kollidiert nicht mit statischen oder anderen Pluginrouten.
- [ ] Queryparameter sind explizit im Manifest beschrieben.
- [ ] Body-Content-Type und endliches Größenlimit sind definiert.
- [ ] `handle()` dispatcht die Endpunkt-ID.
- [ ] Handler validiert Query/Body und gibt strukturierte Fehler zurück.
- [ ] Plugin verwendet keine Rocket- oder `UserApi`-Typen.
- [ ] Plugin-README in Deutsch und Englisch ist aktualisiert.
- [ ] ABI-Version und Konstruktorsymbol stimmen mit dem Host überein.
- [ ] Katalog-, OpenAPI-, Handler- und Bibliotheksintegrationstests bestehen.

## 16. Relevante Dateien

| Datei                                                                                               | Rolle                                                               |
| --------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| [`UserApi/src/ApiHelper/ApiStartUp.rs`](../UserApi/src/ApiHelper/ApiStartUp.rs)                     | Startup, statische und dynamische Routen, OpenAPI, Swagger          |
| [`UserApi/src/RestApi/StaticApi/mod.rs`](../UserApi/src/RestApi/StaticApi/mod.rs)                   | statische Rocket-Routen und Swagger-Assets                          |
| [`UserApi/src/RestApi/DynamicApi/mod.rs`](../UserApi/src/RestApi/DynamicApi/mod.rs)                 | dynamischer Rocket-Adapter, Request-Handler und OpenAPI-Erweiterung |
| [`UserApi/src/RestApi/query.rs`](../UserApi/src/RestApi/query.rs)                                   | statische Querymetadata und OpenAPI-Multiline-Markierung            |
| [`UserApi/swagger_assets/swagger-index.css`](../UserApi/swagger_assets/swagger-index.css)           | Layout der Queryeingabe                                             |
| [`UserApi/swagger_assets/swagger-initializer.js`](../UserApi/swagger_assets/swagger-initializer.js) | Swagger-Textarea-Komponente                                         |
| [`PluginContracts/src/ApiContract.rs`](../PluginContracts/src/ApiContract.rs)                       | Manifest-, Endpunkt-, Request-, Response- und Katalogtypen          |
| [`PluginContracts/src/IPlugin.rs`](../PluginContracts/src/IPlugin.rs)                               | Plugintrait und exportierter Constructor                            |
| [`PluginHost/src/PluginManager/mod.rs`](../PluginHost/src/PluginManager/mod.rs)                     | Bibliotheks- und Plugin-Lifecycle                                   |
| [`PluginHost/src/PluginHostInstance/mod.rs`](../PluginHost/src/PluginHostInstance/mod.rs)          | explizite Runtime-Instanz und Dispatch                                        |
| [`Plugins/ProcessTracker/src/Api/mod.rs`](../Plugins/ProcessTracker/src/Api/mod.rs)                 | ProcessTracker-Manifest und Handler                                 |
| [`Plugins/VariantFilter/src/Api/mod.rs`](../Plugins/VariantFilter/src/Api/mod.rs)                   | VariantFilter-Manifest und Handler                                  |

## 17. Zusammenfassung

Die Architektur trennt HTTP-Plattform und Fachplugins klar:

```text
Statisch:
Rocket + Login + Keycloak/LDAP + Session + UMA + CORS
+ OpenAPI/Swagger + Plattform-Endpunkte

Dynamisch:
Pluginmanifest + fachliche Endpunkte + Funktionsmapping
+ Query-/Body-Validierung + Domainausführung
```

Ein statischer Endpunkt wird als typisierter Rocket-Handler erstellt und in `openapi_get_routes_spec!` aufgenommen. Ein dynamischer Endpunkt wird im Pluginmanifest beschrieben, über `IPlugin::handle_endpoint()` verarbeitet und beim Start vom `PluginRouteFactory` in Rocket und OpenAPI eingebunden. Die Sicherheitsgrenze bleibt in beiden Fällen vollständig in `UserApi`.

### VariantFilter: begrenzte Session-Caches

Der `VariantFilter` verwendet ausschließlich begrenzte In-Memory-Caches. Der SNV-Cache hat standardmäßig einen Idle-TTL von 30 Minuten, maximal 16 Sessions und 256 MiB geschätzten Resident-Speicher. Der kurzlebige Filterergebnis-Cache hat standardmäßig 10 Minuten, maximal 16 Sessions und 128 MiB. Überschreibungen erfolgen über `VARIANT_FILTER_*_CACHE_*`-Umgebungsvariablen. Die Speichergrenze basiert auf einer konservativen Schätzung der serialisierten Nutzlast mit Sicherheitsfaktor und Verwaltungs-Overhead.
