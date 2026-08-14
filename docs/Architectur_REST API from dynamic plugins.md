# Architekturvorschlag: REST-Endpunkte aus dynamischen Plugins

## 1. Ausgangslage

Grundlage der Analyse ist die zuletzt hochgeladene Projektfassung **`EZF-Backend(9).zip`**.

Die aktuelle Architektur besitzt vier wesentliche Eigenschaften:

1. `UserApi` enthält sämtliche Rocket-Routen statisch in `UserApi/src/RestApi/ApiDef.rs`.
2. `UserApi/src/ApiHelper/ApiStartUp.rs` registriert diese Routen über `openapi_get_routes!`.
3. Die Zuordnung einer fachlichen Funktion zu einem Plugin erfolgt über `MainConfig.function_modules`.
4. Plugins werden größtenteils erst beim ersten Funktionsaufruf geladen.

Die gewünschte Zielarchitektur sollte diese Verantwortlichkeiten so trennen:

- **`UserApi` bleibt Eigentümer von Rocket, HTTP, Login, Session, Keycloak, LDAP, Autorisierung, CORS, OpenAPI-Zusammenführung und Serverstart.**
- **Plugins exportieren ihre fachlichen Endpunktbeschreibungen und implementieren die fachliche Verarbeitung.**
- **Der PluginManager lädt alle API-Plugins vor dem Rocket-Start und erstellt daraus einen unveränderlichen Endpunkt- und Funktionskatalog.**
- **Die eigentlichen `rocket::Route`-Objekte werden weiterhin ausschließlich von `UserApi` erzeugt.**
- **`function_modules` wird durch die Selbstregistrierung der Plugins ersetzt.**

## 2. Zentrale Architekturentscheidung

### Nicht empfohlen: Plugins geben direkt `Vec<rocket::Route>` zurück

Eine naheliegende Erweiterung wäre:

```rust
pub trait IPlugin {
    fn routes(&self) -> Vec<rocket::Route>;
}
```

Davon rate ich ab.

Dies hätte mehrere Nachteile:

- Alle Plugins müssten direkt von Rocket abhängen.
- Die Rocket-Version würde Bestandteil des Plugin-Vertrags.
- Plugins müssten auf Request Guards aus `UserApi` zugreifen oder Authentifizierung selbst nachbauen.
- Ein Plugin könnte versehentlich oder absichtlich eine Route ohne zentrale Authentifizierung registrieren.
- `UserApi` und Plugin wären über Rocket-interne Typen sehr eng gekoppelt.
- Der ohnehin nicht stabile Rust-ABI-Vertrag der dynamischen Bibliotheken würde um weitere komplexe Typen erweitert.
- Die OpenAPI-Dokumentation ließe sich nur schwer zentral zusammenführen.
- Ein Wechsel des HTTP-Frameworks wäre praktisch ausgeschlossen.

### Empfohlen: Plugin exportiert einen frameworkneutralen Endpunkt-Manifest

Das Plugin liefert:

- Plugin-Metadaten,
- unterstützte Funktionsnamen,
- fachliche Endpunktbeschreibungen,
- einen generischen Endpunkt-Dispatcher.

`UserApi` übersetzt die Beschreibungen anschließend in echte Rocket-Routen.

```text
Plugin
  │
  │ PluginManifest
  │ Endpunktbeschreibungen
  │ Funktionsbeschreibungen
  ▼
PluginManager
  │
  │ validierter PluginCatalog
  ▼
UserApi
  │
  │ Rocket-Routen erzeugen
  │ Authentifizierung erzwingen
  │ Autorisierung erzwingen
  ▼
Rocket
```

Damit exportiert ein Plugin seine REST-API, ohne Eigentümer des HTTP-Servers oder des Login-Verfahrens zu werden.

---

## 3. Zielarchitektur

```mermaid
flowchart TB
    BackendSrv["BackendSrv"]

    Config["Statische Hauptkonfiguration"]
    Bootstrap["Plugin-Bootstrap"]
    Manager["PluginManager"]
    Catalog["Unveränderlicher PluginCatalog"]

    UserApi["UserApi / Rocket-Startup"]
    StaticRoutes["Statische Plattform-Routen"]
    RouteFactory["PluginRouteFactory"]
    Auth["Authentifizierung und Autorisierung"]
    Dispatcher["PluginEndpointDispatcher"]

    ProcessTracker["ProcessTracker"]
    VariantFilter["VariantFilter"]
    PatientData["PatientData"]
    Panels["Panels"]

    MolgenDB["MolgenDB"]
    Onkostar["Onkostar"]

    BackendSrv --> Config
    BackendSrv --> Bootstrap
    Bootstrap --> Manager
    Manager --> ProcessTracker
    Manager --> VariantFilter
    Manager --> PatientData
    Manager --> Panels
    Manager --> Catalog

    BackendSrv --> UserApi
    Catalog --> UserApi
    UserApi --> StaticRoutes
    UserApi --> RouteFactory
    RouteFactory --> Auth
    Auth --> Dispatcher

    Dispatcher --> ProcessTracker
    Dispatcher --> VariantFilter
    Dispatcher --> PatientData
    Dispatcher --> Panels

    ProcessTracker --> MolgenDB
    VariantFilter --> MolgenDB
    PatientData --> MolgenDB
    PatientData -. optional .-> Onkostar
```

### Verantwortlichkeiten

| Komponente | Verantwortung |
|---|---|
| `BackendSrv` | Prozessstart, Hauptkonfiguration, CLI, Initialisierung des Plugin-Runtimes |
| `UserApi` | Rocket-Start, HTTP, Request Guards, Keycloak/LDAP, Sessions, Autorisierung, Antwortkonvertierung |
| `PluginManager` | Bibliotheken laden, Manifeste validieren, Funktions- und Endpunktkatalog erstellen |
| Fachplugin | Endpunkte deklarieren, Requests validieren, fachliche Operationen ausführen |
| Datenbankplugin | Persistenz und Datenzugriff, normalerweise keine direkten HTTP-Endpunkte |
| Hauptkonfiguration | Deployment-, Login-, CORS-, Autorisierungs- und Plugin-Aktivierungseinstellungen |
| Plugin-Konfiguration | Plugin-spezifische Einstellungen |

---

## 4. Welche Endpunkte bleiben statisch?

Alle Endpunkte für Anmeldung, Sessionverwaltung und Plattformbetrieb bleiben in `UserApi`.

### Statische Login- und Session-Endpunkte

```text
/login
/redirect
/logout
/getlogout
/getLoginUrl
/getLogoutUrl
/isAuthenticated
```

Dazu bleiben ebenfalls statisch:

```text
/version
/persistLogFromUi
/openapi.json
/docs
OPTIONS /<_..>
```

Auch die folgenden Implementierungen verbleiben vollständig in `UserApi`:

- OIDC Authorization Code Flow,
- Keycloak-Discovery,
- LDAP-/ADFS-Broker-Verfahren über Keycloak,
- JWKS- und Signaturprüfung,
- Token-Refresh,
- Session-Cookies,
- Keycloak-UMA-Autorisierung,
- Request Guards,
- CORS,
- Fehlerabbildung auf HTTP-Statuscodes,
- Rocket-Startup und Rocket-Konfiguration.

Ein Plugin erhält weder:

- den Keycloak-Client-Secret,
- das Access-Token,
- das Identity-Token,
- das LDAP-/Boundary-Token,
- den Inhalt des Session-Cookies,
- noch direkten Zugriff auf den `CookieJar`.

---

## 5. Zuordnung der bestehenden fachlichen Endpunkte

### ProcessTracker

Folgende Endpunkte stellen eindeutig Funktionen des `ProcessTracker`-Plugins dar:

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

Die dazugehörigen fachlichen Funktionen werden ebenfalls vom Plugin registriert:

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
ProcessTemplateImporter
DatasetImporter
DatasetExporter
PersistAllPatientsForAnalysis
```

### VariantFilter

```text
POST /loadSnvData
GET  /getSnvCache
```

Registrierte Funktionen:

```text
LoadSnvData
GetSnvCache
```

### Patientendaten

Für diese Endpunkte existiert derzeit kein eigenständiges fachliches Plugin:

```text
GET  /getTableRowCount
GET  /getPatientList
POST /persistPatient
```

Die aktuelle Implementierung greift direkt beziehungsweise über den allgemeinen `PatientManager` auf `MolgenDB` zu.

Architektonisch sauber wäre ein neues Domain-Plugin:

```text
Plugins/PatientData
```

Dieses Plugin würde die drei Patientenendpunkte besitzen und Datenbankplugins nur als Infrastruktur verwenden.

Eine weniger aufwendige Übergangslösung wäre, die Endpunkte zunächst `ProcessTracker` zuzuordnen. Langfristig ist ein separates `PatientData`-Plugin jedoch klarer, weil Datenbankplugins keine HTTP-Fachlogik übernehmen sollten.

### Panels

`Panels` exportiert zunächst keine REST-Endpunkte. Das Plugin kann später eigene Endpunkte ergänzen, sobald seine fachlichen Operationen vollständig definiert sind.

### MolgenDB und Onkostar

Diese Plugins bleiben Datenquellen und exportieren standardmäßig keine öffentlichen HTTP-Endpunkte.

Das verhindert, dass Datenbankdetails zur externen API werden.

---

## 6. Neuer Plugin-Vertrag

Die API-Vertragstypen sollten frameworkneutral in `UseCases` liegen, beispielsweise unter:

```text
UseCases/src/Plugin/ApiContract.rs
```

### Plugin-Manifest

```rust
#[derive(Debug, Clone)]
pub struct PluginManifest {
    pub contract_version: u32,
    pub name: String,
    pub version: String,
    pub kind: PluginKind,
    pub functions: Vec<PluginFunctionDescriptor>,
    pub endpoints: Vec<PluginEndpointDescriptor>,
    pub dependencies: Vec<PluginDependency>,
}
```

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginKind {
    Domain,
    DataSource,
}
```

### Funktionsbeschreibung

```rust
#[derive(Debug, Clone)]
pub struct PluginFunctionDescriptor {
    /// Global eindeutiger Funktionsname.
    pub name: String,

    /// Optionale ältere Namen für eine Übergangsphase.
    pub aliases: Vec<String>,
}
```

Das Plugin `ProcessTracker` würde beispielsweise selbst deklarieren:

```rust
PluginFunctionDescriptor {
    name: "GetProcessListByPatientId".to_owned(),
    aliases: Vec::new(),
}
```

Damit entfällt die Konfiguration:

```json
[
  [
    {
      "key": "GetProcessListByPatientId"
    },
    "ProcessTracker"
  ]
]
```

### Endpunktbeschreibung

```rust
#[derive(Debug, Clone)]
pub struct PluginEndpointDescriptor {
    /// Innerhalb des Plugins eindeutige ID.
    pub id: String,

    /// Fachlicher Dispatcher beziehungsweise Handler.
    pub handler: String,

    pub method: PluginHttpMethod,

    /// Pfad relativ zur zentralen baseUrlExtension.
    pub path: String,

    /// Erwarteter Request-Content-Type.
    pub consumes: Option<String>,

    /// Antwort-Content-Type.
    pub produces: String,

    /// Maximale Body-Größe.
    pub max_body_bytes: Option<u64>,

    /// OpenAPI-Tag.
    pub tag: Option<String>,

    pub summary: Option<String>,
}
```

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginHttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}
```

Beispiel aus `VariantFilter`:

```rust
PluginEndpointDescriptor {
    id: "load-snv-data".to_owned(),
    handler: "LoadSnvData".to_owned(),
    method: PluginHttpMethod::Post,
    path: "/loadSnvData".to_owned(),
    consumes: Some("application/json".to_owned()),
    produces: "application/json".to_owned(),
    max_body_bytes: Some(2 * 1024 * 1024),
    tag: Some("Genetic data".to_owned()),
    summary: Some("Loads SNV data into the session-related cache".to_owned()),
}
```

### Request-Kontext

Das Plugin erhält ausschließlich einen bereinigten Kontext:

```rust
#[derive(Debug, Clone)]
pub struct PluginEndpointRequest {
    pub endpoint_id: String,
    pub method: PluginHttpMethod,
    pub raw_path: String,
    pub raw_query: Option<String>,
    pub query: Vec<(String, String)>,
    pub path_parameters: Vec<(String, String)>,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
    pub principal: PluginPrincipal,
}
```

```rust
#[derive(Debug, Clone)]
pub struct PluginPrincipal {
    pub user_id: String,
    pub username: String,
    pub given_name: String,
    pub family_name: String,
    pub groups: Vec<String>,

    /// Undurchsichtiger, aus der Sitzung abgeleiteter Bezeichner.
    /// Kein JWT und kein Cookie-Inhalt.
    pub session_id: String,
}
```

`VariantFilter` kann `session_id` als Cache-Schlüssel verwenden, ohne Zugriff auf das eigentliche Session-Token zu erhalten.

### Plugin-Antwort

```rust
#[derive(Debug, Clone)]
pub struct PluginEndpointResponse {
    pub status: u16,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}
```

Fehler sollten nicht als `UserApi::NetworkResponse` zurückgegeben werden, weil dies eine Abhängigkeit des Plugins von `UserApi` erzeugen würde.

```rust
#[derive(Debug, Clone)]
pub struct PluginEndpointError {
    pub status: u16,
    pub code: String,
    pub user_message: String,
    pub detailed_message: Option<String>,
}
```

`UserApi` konvertiert diese Struktur zentral in eine Rocket-Antwort.

---

## 7. Vorgeschlagene Erweiterung von `IPlugin`

Eine mögliche Übergangsversion des Traits:

```rust
pub trait IPlugin: Send + Sync + 'static {
    fn to_box(&self) -> Box<dyn IPlugin>;

    fn manifest(&self) -> PluginManifest;

    fn isLoaded(&self) -> bool {
        false
    }

    fn name(&self) -> String;

    fn on_load(
        &mut self,
        context: &PluginLoadContext,
    ) -> Result<(), PluginLifecycleError>;

    fn on_unload(&mut self) -> Result<(), PluginLifecycleError>;

    fn handle_endpoint(
        &mut self,
        request: PluginEndpointRequest,
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        Err(PluginEndpointError::not_supported(
            &request.endpoint_id,
        ))
    }

    /*
     * Bestehender Vertrag während der Migration.
     */
    fn getDomain(&mut self) -> &mut dyn IDomain;

    fn domainSetup(
        &mut self,
        path: Option<&str>,
        protocol: &Protocol,
    );

    fn buildProtocol(
        &mut self,
        _function: &str,
        _params: &str,
    ) -> Protocol {
        unimplemented!()
    }
}
```

### Warum `handle_endpoint(&mut self, ...)`?

Die aktuellen Plugins verwenden veränderlichen Zustand:

- `domainSetup`,
- `operation`,
- `database`,
- Request-Kontext.

Der PluginManager sollte deshalb pro Request mit `to_box()` eine Request-Instanz erstellen:

```text
globales geladenes Plugin
        │
        │ to_box()
        ▼
Request-spezifische Plugin-Instanz
        │
        │ handle_endpoint()
        ▼
Antwort
```

Der globale PluginManager-Lock darf dabei nur für das Finden und Klonen des Plugins gehalten werden. Die fachliche Verarbeitung erfolgt nach Freigabe des Locks.

Dadurch werden verschachtelte Aufrufe wie:

```text
VariantFilter -> MolgenDB
ProcessTracker -> MolgenDB
```

nicht durch einen globalen Mutex blockiert.

---

## 8. Plugin-Manifest-Beispiel für ProcessTracker

```rust
impl IPlugin for ProcessTracker {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            contract_version: 1,
            name: "ProcessTracker".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            kind: PluginKind::Domain,
            functions: process_tracker_functions(),
            endpoints: process_tracker_endpoints(),
            dependencies: vec![
                PluginDependency::DataSource {
                    name: "MolgenDB".to_owned(),
                    required: true,
                },
            ],
        }
    }

    fn handle_endpoint(
        &mut self,
        request: PluginEndpointRequest,
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        match request.endpoint_id.as_str() {
            "get-process-list-by-id" => {
                api::get_process_list_by_id(self, request)
            }
            "get-process-by-id" => {
                api::get_process_by_id(self, request)
            }
            "get-form-by-id" => {
                api::get_form_by_id(self, request)
            }
            "persist-process-form" => {
                api::persist_process_form(self, request)
            }
            endpoint => Err(
                PluginEndpointError::not_supported(endpoint)
            ),
        }
    }

    // Bestehende Methoden während der Migration ...
}
```

Die bisherigen Funktionen aus:

```text
UserApi/src/RestApi/handlers.rs
UserApi/src/ApiHelper/ApiCalls.rs
```

würden dabei nicht vollständig kopiert. Sie sollten nach Zuständigkeit zerlegt werden:

```text
Plugins/ProcessTracker/src/Api/
├── mod.rs
├── endpoints.rs
├── query.rs
├── request.rs
├── response.rs
└── handlers.rs
```

Allgemeine HTTP- und Authentifizierungslogik bleibt in `UserApi`.

---

## 9. PluginCatalog

Nach dem Laden aller Plugins erstellt der PluginManager einen unveränderlichen Katalog:

```rust
pub struct PluginCatalog {
    pub plugins: HashMap<String, PluginRegistration>,

    pub function_owners:
        HashMap<String, PluginFunctionBinding>,

    pub endpoint_owners:
        HashMap<PluginRouteKey, PluginEndpointBinding>,
}
```

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PluginRouteKey {
    pub method: PluginHttpMethod,
    pub normalized_path: String,
}
```

### Validierungen beim Startup

Der Server darf nur starten, wenn:

- alle erforderlichen Plugins geladen wurden,
- alle Plugin-Namen eindeutig sind,
- alle Funktionsnamen eindeutig sind,
- alle Kombinationen aus HTTP-Methode und Pfad eindeutig sind,
- alle Endpunkt-IDs innerhalb eines Plugins eindeutig sind,
- alle Pfade mit `/` beginnen,
- keine Pfade `..`, Query-Strings oder Fragmente enthalten,
- kein Plugin eine reservierte statische Route überschreibt,
- alle deklarierten Pflichtabhängigkeiten vorhanden sind,
- die Plugin-Vertragsversion unterstützt wird,
- die Autorisierungskonfiguration jeden Endpunkt abdeckt.

Bei einer Kollision darf nicht „das zuletzt geladene Plugin“ gewinnen. Der API-Start muss mit einer verständlichen Fehlermeldung abbrechen.

---

## 10. Reservierte statische Routen

Der PluginManager beziehungsweise die `PluginRouteFactory` sollte mindestens diese Pfade sperren:

```text
/login
/redirect
/logout
/getlogout
/getLoginUrl
/getLogoutUrl
/isAuthenticated
/version
/persistLogFromUi
/openapi.json
/docs
```

Die Prüfung sollte normalisiert und unabhängig von Groß-/Kleinschreibung erfolgen.

Beispiel:

```text
/getLoginUrl
/getloginurl
/getLoginUrl/
```

müssen als derselbe reservierte Pfad behandelt werden.

---

## 11. Neue Startup-Sequenz

```mermaid
sequenceDiagram
    participant Main as BackendSrv
    participant Config as MainSetup
    participant PM as PluginManager
    participant Plugins as API-Plugins
    participant API as UserApi
    participant Rocket

    Main->>Config: prepareStartup()
    Config-->>Main: MainConfig

    Main->>PM: initialize(plugin_root)
    PM->>Plugins: Bibliotheken laden
    PM->>Plugins: on_load(context)
    PM->>Plugins: manifest()
    Plugins-->>PM: Funktionen und Endpunkte

    PM->>PM: Manifeste validieren
    PM->>PM: PluginCatalog erstellen
    PM-->>Main: Arc<PluginCatalog>

    Main->>API: startApi(catalog)
    API->>API: statische Login-Routen erzeugen
    API->>API: Plugin-Endpunkte in Rocket-Routen übersetzen
    API->>API: OpenAPI-Dokumente zusammenführen
    API->>Rocket: launch()
```

### Wichtige Konsequenz

API-Plugins müssen vor dem Rocket-Start geladen sein.

Ein dynamisches Hinzufügen oder Entfernen von HTTP-Endpunkten nach `Rocket::launch()` sollte zunächst nicht unterstützt werden. Änderungen an API-Plugins erfordern einen Prozessneustart.

Datenbankplugins ohne eigene HTTP-Endpunkte können weiterhin bei Bedarf geladen werden.

---

## 12. Rocket-Adapter in `UserApi`

Neue Dateien könnten sein:

```text
UserApi/src/RestApi/PluginApi/
├── mod.rs
├── RouteFactory.rs
├── RouteHandler.rs
├── RequestAdapter.rs
├── ResponseAdapter.rs
└── OpenApiMerger.rs
```

### Verantwortlichkeit des generischen RouteHandlers

Der statische Handler führt immer diese Reihenfolge aus:

```text
1. Route wurde vom validierten PluginCatalog erzeugt
2. Session authentifizieren
3. Benutzer über Keycloak autorisieren
4. Request-Body-Größe prüfen
5. Sicheren PluginPrincipal erzeugen
6. Plugin-Request erstellen
7. Request-spezifische Plugin-Instanz erzeugen
8. Plugin-Endpunkt aufrufen
9. Plugin-Antwort in Rocket-Antwort konvertieren
```

```mermaid
sequenceDiagram
    participant Browser
    participant UserApi
    participant Auth as Keycloak/LDAP-Loginlogik
    participant Catalog as PluginCatalog
    participant Plugin

    Browser->>UserApi: Fachlicher HTTP-Request
    UserApi->>Auth: Session validieren
    Auth-->>UserApi: Authentifizierter Benutzer
    UserApi->>Auth: UMA-Berechtigung prüfen
    Auth-->>UserApi: erlaubt

    UserApi->>Catalog: Endpunktbindung
    Catalog-->>UserApi: Plugin + Endpoint-ID

    UserApi->>Plugin: handle_endpoint(sicherer Kontext)
    Plugin-->>UserApi: PluginEndpointResponse
    UserApi-->>Browser: HTTP-Antwort
```

Das Plugin kann Authentifizierung dadurch weder umgehen noch ersetzen.

---

## 13. Keycloak- und LDAP-Abgrenzung

Die Umstellung verändert das Login-Verfahren nicht.

Unabhängig davon, ob die Benutzeridentität stammt aus:

- einem lokalen Keycloak-Benutzer,
- LDAP beziehungsweise Active Directory,
- ADFS,
- oder einem anderen durch Keycloak vermittelten Identity Provider,

erhält das Plugin ausschließlich den bereits validierten `PluginPrincipal`.

Beispiel:

```rust
PluginPrincipal {
    user_id: "user@example.org".to_owned(),
    username: "example-user".to_owned(),
    given_name: "Example".to_owned(),
    family_name: "User".to_owned(),
    groups: vec!["MV/example-group".to_owned()],
    session_id: "opaque-session-hash".to_owned(),
}
```

Das Plugin kennt nicht:

- den verwendeten Identity Provider,
- das Passwort,
- LDAP-Verbindungsparameter,
- Keycloak-Client-Secrets,
- oder die JWT-Signaturschlüssel.

Ein Feld wie `identity_source` sollte nur dann ergänzt werden, wenn ein Plugin nachweislich eine fachliche Entscheidung davon abhängig machen muss. Für die aktuelle Funktionalität ist das nicht erforderlich.

---

## 14. Autorisierung bleibt zentral

`authorization_lists` sollte zunächst in der Hauptkonfiguration bleiben.

Das ist sinnvoll, weil die Entscheidung, ob ein Endpunkt:

- lediglich eine gültige Anmeldung benötigt,
- eine Keycloak-UMA-Leseberechtigung benötigt,
- eine Schreibberechtigung benötigt,
- oder pro Prozess-ID geprüft werden muss,

eine Deployment- und Sicherheitsentscheidung ist.

Das Plugin deklariert den kanonischen Pfad. `UserApi` verwendet weiterhin:

- den tatsächlichen Request-Pfad,
- die HTTP-Methode,
- die Queryparameter,
- die Benutzergruppen,
- und die Keycloak-UMA-Entscheidung.

### Fail-closed-Regel

Wenn ein Plugin-Endpunkt nicht durch die zentrale Autorisierungskonfiguration abgedeckt ist, sollte der Startup fehlschlagen oder der Endpunkt standardmäßig gesperrt werden.

Er darf nicht automatisch öffentlich werden.

---

## 15. Ablösung von `function_modules`

### Bisher

```rust
let plugin_name =
    findValue(&function, &main_config.function_modules);

UseCases::Plugin::Factory::apply_plugin(
    user,
    plugin_name,
    None,
    &function,
    &params,
);
```

### Neu

```rust
UseCases::Plugin::Factory::invoke_function(
    user,
    &function,
    None,
    &params,
);
```

Der PluginManager löst den Besitzer über den beim Startup aufgebauten Katalog auf:

```text
GetTemplateProcessList        -> ProcessTracker
PersistProcessForm            -> ProcessTracker
LoadSnvData                   -> VariantFilter
GetSnvCache                   -> VariantFilter
GetPatientList                -> PatientData
PersistPatient                -> PatientData
```

### Auswirkungen auf die Konfiguration

`MainConfig.function_modules` sollte schrittweise entfernt werden.

Für eine Übergangsversion bietet sich an:

1. Feld weiterhin mit `#[serde(default)]` einlesen.
2. Plugin-Katalog unabhängig davon erstellen.
3. Bestehende Einträge gegen das Plugin-Manifest prüfen.
4. Bei Abweichungen eine Warnung ausgeben.
5. Nach erfolgreicher Migration das Feld vollständig entfernen.

Die Prüfung in `Infrastructure/src/MainSetup.rs`, die einen leeren `function_modules`-Block ablehnt, muss entfallen.

### CLI berücksichtigen

Import und Export verwenden ebenfalls ProcessTracker-Funktionen.

Deshalb muss der PluginCatalog nicht nur vor dem REST-API-Start, sondern auch vor diesen CLI-Aktionen verfügbar sein:

```text
prepareStartup()
      │
      ▼
PluginManager::initialize()
      │
      ├── CLI import/export
      └── UserApi::startApi()
```

Die REST-API selbst wird weiterhin vom statischen `UserApi` gestartet.

---

## 16. OpenAPI und Swagger

Die aktuelle Verwendung von:

```rust
openapi_get_routes![ ... ]
```

funktioniert nur für statisch bekannte Rocket-Handler.

Dynamische Plugin-Endpunkte benötigen daher einen neuen Ansatz.

### Empfohlene Lösung

Jedes API-Plugin exportiert zusätzlich ein OpenAPI-Fragment:

```rust
fn openapi_fragment(&self) -> Option<String> {
    Some(include_str!("../openapi.json").to_owned())
}
```

Alternativ kann das Fragment zur Buildzeit aus Plugin-Datentypen generiert werden.

`UserApi` führt beim Startup zusammen:

```text
statische Plattform-OpenAPI
+ ProcessTracker-OpenAPI
+ VariantFilter-OpenAPI
+ PatientData-OpenAPI
= /openapi.json
```

Dabei müssen ebenfalls Pfad- und Schema-Kollisionen geprüft werden.

Die bisherigen Endpunkte mit dem Suffix `Test`, die lediglich auf den eigentlichen Endpunkt umleiten, sollten nicht in die Plugins übernommen werden. Beispiele gehören direkt in die OpenAPI-Beschreibung.

---

## 17. Kritische Voraussetzung: Library-Lebenszyklus korrigieren

Im aktuellen `PluginManager` wird die Bibliothek ungefähr so geladen:

```rust
let lib = Library::new(path)?;
let constructor = lib.get(b"Instantiate")?;
let plugin = constructor();

Ok(LoadedPlugin { plugin })
```

Der `Library`-Handle wird beim Verlassen der Methode freigegeben, während das Pluginobjekt und seine VTable weiterverwendet werden.

Bevor Plugins langfristig Endpunkt-Handler bereitstellen, muss der PluginManager sowohl Plugin als auch Bibliothek dauerhaft halten:

```rust
pub struct PluginItem {
    path: PathBuf,

    /*
     * Option erlaubt kontrolliertes Löschen des Pluginobjekts,
     * bevor die Bibliothek freigegeben wird.
     */
    plugin: Option<Box<dyn IPlugin>>,

    library: Library,

    manifest: PluginManifest,
}
```

```rust
impl Drop for PluginItem {
    fn drop(&mut self) {
        if let Some(mut plugin) = self.plugin.take() {
            let _ = plugin.on_unload();
            drop(plugin);
        }

        /*
         * library wird erst danach freigegeben.
         */
    }
}
```

Dieser Punkt ist keine optionale Optimierung, sondern Voraussetzung für eine belastbare Endpunktarchitektur.

---

## 18. Versionierter Plugin-Vertrag

Da das Trait-Layout geändert wird, müssen alle Plugins gemeinsam neu gebaut werden.

Zusätzlich sollte der exportierte Constructor versioniert werden:

```rust
#[unsafe(no_mangle)]
pub unsafe extern "C" fn InstantiateV2() -> Box<dyn IPlugin> {
    CreatePlugin()
}
```

Der PluginManager lädt ausschließlich:

```text
InstantiateV2
```

Dadurch wird verhindert, dass versehentlich ein altes Plugin mit einem inkompatiblen `IPlugin`-Layout geladen wird.

Wichtig bleibt: Ein `Box<dyn IPlugin>` über eine dynamische Bibliotheksgrenze ist kein langfristig stabiler Rust-ABI-Vertrag. Für Plugins, die unabhängig vom Backend-Workspace gebaut werden sollen, wäre später eine der folgenden Varianten sinnvoll:

- eine C-kompatible VTable,
- `abi_stable`,
- oder ein prozessgetrenntes Plugin-Protokoll.

Für die aktuelle Workspace-Struktur ist eine gemeinsam festgelegte Rust-Version, identische Abhängigkeiten und ein versionierter Constructor eine praktikable erste Stufe.

---

## 19. Plugin-Lifecycle

Die Konstruktoren sollten künftig keine globale Startup-Sequenz mehr ausführen.

Aktuell rufen unter anderem Plugins in `CreatePlugin()` erneut `prepareStartup()` auf. In der Zielarchitektur sollte der Ablauf sein:

```rust
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(ProcessTracker::new())
}
```

Die Initialisierung erfolgt anschließend kontrolliert:

```rust
plugin.on_load(&PluginLoadContext {
    plugin_root,
    plugin_config_root,
    environment,
})?;
```

Vorteile:

- keine wiederholte Hauptkonfiguration,
- keine versteckten I/O-Operationen im Constructor,
- klarer Fehlerpfad,
- besser testbare Plugins,
- einheitliche Startup-Reihenfolge.

---

## 20. Aktivierung von Plugins

Die Funktionszuordnung verschwindet aus der Hauptkonfiguration. Die Aktivierung eines Plugins sollte jedoch weiterhin zentral steuerbar sein.

Beispiel:

```json
{
  "plugins": {
    "enabled": [
      "ProcessTracker",
      "VariantFilter",
      "PatientData"
    ],
    "required": [
      "ProcessTracker",
      "PatientData"
    ],
    "fail_on_optional_plugin_error": false
  }
}
```

Bedeutung:

- `enabled`: Nur diese API-Plugins dürfen Endpunkte veröffentlichen.
- `required`: Ein Ladefehler verhindert den Backend-Start.
- optionale Plugins können bei Fehlern ausgelassen werden.
- Datenbankplugins werden über Plugin-Abhängigkeiten oder ihre bestehende Konfiguration geladen.

Die Hauptkonfiguration entscheidet damit weiterhin, **welche Plugins aktiv sind**, aber nicht mehr, **welches Plugin welchen Funktionsnamen besitzt**.

---

## 21. Empfohlene Migrationsreihenfolge

### Phase 1: Plugin-Runtime absichern

- `Library`-Handle im `PluginItem` speichern.
- versionierten Constructor einführen.
- Plugin-Vertragsversion ergänzen.
- Plugin-Lock vor fachlicher Verarbeitung freigeben.
- Plugin-Konstruktoren von `prepareStartup()` entkoppeln.

### Phase 2: Manifest und Katalog

- `PluginManifest` ergänzen.
- Funktionsregistrierung implementieren.
- `PluginCatalog` erstellen.
- doppelte Funktionen und Endpunkte validieren.
- `function_modules` nur noch als Kompatibilitätsprüfung verwenden.

### Phase 3: VariantFilter migrieren

`VariantFilter` eignet sich als erster Kandidat, weil es nur zwei Endpunkte besitzt:

```text
POST /loadSnvData
GET  /getSnvCache
```

Dabei kann der sichere Übergabemechanismus für den Session-Cache entwickelt und getestet werden.

### Phase 4: ProcessTracker migrieren

- Prozessrouten,
- Formularrouten,
- View-Routen,
- Template-Persistenz,
- Queryvalidierung,
- Request-/Response-Datentypen.

### Phase 5: PatientData ergänzen

Neues Plugin für:

```text
GET  /getTableRowCount
GET  /getPatientList
POST /persistPatient
```

### Phase 6: Statische Fachrouten entfernen

Aus `UserApi/src/RestApi/ApiDef.rs` verbleiben anschließend nur noch:

- Login,
- Logout,
- Redirect,
- Sessionstatus,
- Version,
- UI-Logging,
- Plattform- und Dokumentationsrouten.

### Phase 7: Konfiguration bereinigen

- `function_modules` entfernen,
- README-Dateien aktualisieren,
- Plugin-READMEs um Endpunkte ergänzen,
- OpenAPI-Fragmente integrieren.

---

## 22. Abnahmekriterien

Die Architektur gilt als erfolgreich umgesetzt, wenn folgende Tests bestehen:

1. Ohne `VariantFilter`-Bibliothek existieren `/loadSnvData` und `/getSnvCache` nicht.
2. Mit `VariantFilter` werden beide Endpunkte automatisch registriert.
3. Zwei Plugins mit derselben Methode und demselben Pfad verhindern den Startup.
4. Zwei Plugins mit demselben Funktionsnamen verhindern den Startup.
5. Ein Plugin kann keine Login- oder Logout-Route überschreiben.
6. Eine Anfrage ohne gültige Session erreicht niemals `handle_endpoint`.
7. Eine nicht autorisierte Anfrage erreicht niemals `handle_endpoint`.
8. Ein Plugin erhält keine JWTs oder Cookie-Inhalte.
9. Verschachtelte Aufrufe wie `VariantFilter -> MolgenDB` verursachen keinen Mutex-Deadlock.
10. Der Plugin-Library-Handle bleibt bis nach dem Löschen des Pluginobjekts erhalten.
11. Die OpenAPI-Ausgabe enthält nur Endpunkte tatsächlich geladener Plugins.
12. CLI-Import und CLI-Export funktionieren ohne `function_modules`.
13. Das Entfernen eines optionalen Plugins beeinträchtigt Login und statische Plattformrouten nicht.
14. Ein Fehler eines erforderlichen Plugins verhindert einen teilweise funktionsfähigen API-Start.

---

## 23. Empfohlene Zielstruktur

```text
UseCases/src/Plugin/
├── ApiContract.rs
├── Catalog.rs
├── Factory.rs
├── PluginManager.rs
└── Validation.rs

UserApi/src/RestApi/
├── StaticApi/
│   ├── Login.rs
│   ├── Session.rs
│   ├── Version.rs
│   └── Logging.rs
└── PluginApi/
    ├── RouteFactory.rs
    ├── RouteHandler.rs
    ├── RequestAdapter.rs
    ├── ResponseAdapter.rs
    └── OpenApiMerger.rs

Plugins/ProcessTracker/src/
├── Api/
│   ├── Manifest.rs
│   ├── Endpoints.rs
│   ├── Handlers.rs
│   ├── Query.rs
│   └── Models.rs
├── Functions/
└── lib.rs

Plugins/VariantFilter/src/
├── Api/
│   ├── Manifest.rs
│   ├── Endpoints.rs
│   └── Handlers.rs
├── Application/
├── Domain/
└── lib.rs

Plugins/PatientData/src/
├── Api/
├── Functions/
└── lib.rs
```

---

## 24. Empfehlung

Die fachlichen Plugins sollten **keine Rocket-Routen direkt exportieren**. Sie sollten ein versioniertes, frameworkneutrales Manifest mit Endpunkt- und Funktionsbeschreibungen sowie einen generischen Endpunkt-Dispatcher bereitstellen.

`UserApi` bleibt die alleinige HTTP- und Sicherheitsgrenze:

```text
Plugin beschreibt den Endpunkt.
UserApi veröffentlicht den Endpunkt.
UserApi authentifiziert und autorisiert.
Plugin verarbeitet die Fachfunktion.
```

Die erste Umsetzung sollte mit der Korrektur des Library-Lebenszyklus und dem neuen `PluginManifest` beginnen. Danach kann `VariantFilter` als Pilotplugin migriert werden, bevor die umfangreicheren `ProcessTracker`-Routen folgen.

Das bestehende geschützte Backend-Startskript ist von dieser fachlichen Aufteilung nicht betroffen; es verwaltet den Rocket-`secret_key` und startet Backend-Kommandos weiterhin mit derselben Konfiguration.