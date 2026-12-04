# Cookbook: Domain-Plugins entwickeln

> Quellstand: 4. Dezember 2026. Diese Anleitung folgt der aktuellen SDK- und Host-Implementierung. Der logische Plugin-Vertrag hat aktuell Version 12; die binäre ABI ist V2.

## 1. Was ist ein Domain-Plugin?

Ein Domain-Plugin besitzt eine fachliche Fähigkeit: Domänenmodell, Application-/Use-Case-Logik, Validierung, Persistenzadapter und dynamische API-Endpoints. Es wird von einer `PluginHostInstance` als dynamische Bibliothek geladen und kommuniziert über `PluginContracts` / ABI V2 mit dem Host.

Ein Domain-Plugin besitzt **keine** Rocket-Routen, Browser-Authentifizierung, Cookie-Policy, Backend-`ApplicationConfig` oder konkreten Datenbanktreiber. HTTP- und Session-Policy liegen in `UserApi`; Datenbankoperationen werden über die `DatabaseContracts`-Capability des Hosts bereitgestellt.

Aktuelle Beispiele:

| Plugin | Verantwortung | Manifest-Endpoints |
|---|---|---|
| `PatientMaster` | Patientenstammdaten und Persistierung | `GET /getTableRowCount`, `GET /getPatientList`, `POST /persistPatient` |
| `ProcessTracker` | Prozessvorlagen, Prozess-/Formulardaten und Datensätze | `GET /getTreeByProcessId`, `GET /getTreeByProcessValueId`, `GET /getProcessListById`, `GET /getProcessById`, `GET /getFormById`, `GET /getRecursiveFormById`, `GET /getFieldExtension`, `GET /getViewByProcessIdRowCount`, `GET /getViewByProcessId`, `POST /persistProcessTemplate`, `POST /persistProcessForm`, `POST /persistRecursiveProcessForm`, `GET /exportDataset`, `POST /importDataset` |
| `VariantFilter` | Sitzungsbezogenes Laden und Filtern von SNV-Daten | `GET /getSnvState`, `GET /getSnvTable`, `POST /filterSnvData`, `POST /loadSnvData` |

## 2. Repository- und Crate-Struktur

Ein Plugin wird als Shared Library (`cdylib`) gebaut. Das Workspace und die aktuellen Plugin-Crates verwenden Rust Edition 2024. Eine typische interne Struktur:

```text
MyDomainPlugin/
├── Cargo.toml
└── src/
    ├── lib.rs             # IPlugin-Implementierung und ABI-Einstiegspunkt
    ├── Api/               # Manifest und Endpoint-Dispatch
    ├── Application/       # Use Cases / Orchestrierung
    ├── Domain/             # Fachliche Typen und Regeln
    ├── Adapters/           # Datenbank- und externe Adapter
    └── Support/            # Mapping / Hilfsfunktionen
```

Die konkreten Layer-Verzeichnisse hängen vom Fachgebiet ab. Entscheidend ist die Abhängigkeitsrichtung: Endpoint-/Adapter-Code ruft Application Use Cases und Domänenregeln auf. Die Domänenlogik hängt nicht von Rocket, `ApplicationConfig` oder einem konkreten Datenbanktreiber ab.

Die `Cargo.toml` eines Plugins muss `PluginContracts` aus derselben aufgelösten SDK-Quelle wie der Host verwenden. In diesem Checkout ist `Plugin-Platform` ein Git-Submodul und enthält das verschachtelte `Plugin-SDK`-Submodul. Integrierte Backend-Crates verwenden lokale SDK-Pfadabhängigkeiten; der Root-Workspace patcht die unveränderliche Git-Abhängigkeit von `VariantFilter` auf dasselbe lokale `PluginContracts`-Crate. Eigenständige Plugin-Repositories sollen weiterhin einen geprüften, unveränderlichen SDK-Commit pinnen. Zwei unabhängige Kopien von `PluginContracts`, `DatabaseContracts` oder `PluginAbi` im selben Build-Graph sind zu vermeiden.

### Aktuelle Repository-Grenze und SDK-Abgleich

`Plugin-Platform` ist bereits ein Git-Submodul mit eigenem Cargo-Workspace. Es enthält `PluginHost`, `PluginExecutionCore`, `PluginIpc`, `PluginWorker`, `PluginTestHost` sowie das verschachtelte `Plugin-SDK`-Submodul. Die SDK-Packages bilden einen eigenen Cargo-Workspace. `PluginTestHost` kann Plugins ohne Start von `BackendSrv` inspizieren und ausführen.

Das verschachtelte SDK-Submodul und die in `Plugins/VariantFilter/Cargo.toml` gepinnte Git-Revision stehen beide auf `ee994ace5f8f032edd3502354b949d148bfb5e54`. Das Backend-Root-`Cargo.toml` patcht diese Git-Quelle auf das lokale `PluginContracts`-Crate; dessen Geschwisterpfadabhängigkeiten sorgen dafür, dass auch `DatabaseContracts` und `PluginAbi` lokal aufgelöst werden. Damit entfallen doppelte SDK-Paketidentitäten im integrierten Backend-Build, während VariantFilter weiterhin eigenständig gegen den unveränderlichen Git-Pin gebaut werden kann. Bei SDK-Änderungen müssen das verschachtelte Submodul und der VariantFilter-Pin gemeinsam fortgeschrieben, die Root-Lockdatei neu erzeugt und `cargo tree -d` geprüft werden.

## 3. Wesentliche Cargo-Einstellungen

Das Library-Target muss eine dynamische Bibliothek sein, beispielsweise:

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
PluginContracts = { path = "../../Plugin-Platform/Plugin-SDK/PluginContracts" }
```

Der Pfad ist beispielhaft für ein Plugin innerhalb dieses Repositories. Für ein unabhängiges Repository wird das SDK entsprechend `Plugin-Platform/Plugin-SDK/README_DE.md` als gepinnte Git-Abhängigkeit eingebunden.

ABI-Strukturen dürfen nicht kopiert oder als zweiter Vertrag nachgebaut werden. `PluginContracts` stellt die benötigten `PluginAbi`- und `DatabaseContracts`-Typen bereit.

## 4. IPlugin implementieren

Die erforderliche Lifecycle-Schnittstelle ist das Trait `PluginContracts::IPlugin::IPlugin`. Ein aktueller Einstiegspunkt hat beispielsweise diese Form:

```rust
use PluginContracts::{
    IPlugin::IPlugin,
    ApiContract::{
        PluginCancellation, PluginEndpointError, PluginEndpointRequest,
        PluginEndpointResponse, PluginHostServices, PluginManifest,
    },
    declare_plugin,
};

#[derive(Clone)]
pub struct MyDomainPlugin {
    loaded: bool,
}

impl IPlugin for MyDomainPlugin {
    fn to_box(&self) -> Box<dyn IPlugin> {
        Box::new(self.clone())
    }

    fn name(&self) -> String {
        "MyDomainPlugin".to_owned()
    }

    fn on_load(&mut self) -> bool {
        self.loaded = true;
        true
    }

    fn on_unload(&mut self, _cancellation: &PluginCancellation) -> bool {
        self.loaded = false;
        true
    }

    fn isLoaded(&self) -> bool {
        self.loaded
    }

    fn manifest(&self) -> PluginManifest {
        Api::manifest()
    }

    fn handle_endpoint(
        &self,
        request: PluginEndpointRequest,
        cancellation: &PluginCancellation,
    ) -> Result<PluginEndpointResponse, PluginEndpointError> {
        if cancellation.is_cancelled() {
            return Err(PluginEndpointError::new(
                499, "plugin_cancelled", "plugin call cancelled", None,
            ));
        }
        Api::handle(request)
    }
}

pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(MyDomainPlugin { loaded: false })
}

declare_plugin!(CreatePlugin);
```

Das Beispiel zeigt die Form; `Clone`, `Send`/`Sync`, State-Ownership und Fehlerbehandlung müssen zur konkreten Implementierung passen. Das Makro `declare_plugin!` exportiert den vom Host erwarteten V2-Instanziierungseinstieg. Die ABI-VTable darf nicht manuell nachgebaut werden.

`on_load_with_host` ist der Hook für Host-Capabilities. Die Default-Implementierung delegiert an `on_load`; bei Datenbank- oder anderen Host-Services wird sie überschrieben. `on_session_closed` ist optional und sollte sitzungsbezogenen Zustand freigeben. `on_destroy` ist ein separater Lifecycle-Hook mit Default-Implementierung.

## 5. Endpoints im Manifest beschreiben

Ein API-Plugin liefert ein `PluginManifest` mit `PluginKind::Domain` und einer Liste von `PluginEndpointDescriptor`s. Die aktuelle Manifest-Vertragskonstante ist `PLUGIN_CONTRACT_VERSION = 12`.

Beispiel:

```rust
use PluginContracts::ApiContract::{get, post, PluginKind, PluginManifest};

pub fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "MyDomainPlugin",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain,
    );
    manifest.endpoints = vec![
        get("My API", "get-items", "/getItems", "Returns items", None, false),
        post("My API", "persist-item", "/persistItem", "Persists an item", None),
    ];
    manifest
}
```

Endpoint-IDs sind stabile Kennungen im Plugin-Vertrag. Pfade werden durch den Katalog normalisiert und validiert. Die Runtime erkennt doppelte Plugin-Namen, Endpoint-IDs und Kollisionen aus HTTP-Methode plus Route. Die HTTP-Route wird unter dem konfigurierten Backend-`baseUrlExtension` montiert; dieses Deployment-Präfix gehört nicht in den Manifest-Pfad.

### Query- und Body-Metadaten

- Der `get`-Helper beschreibt GET-Endpoints. Er kann den üblichen Parameter `query` sowie dessen Pflichtstatus deklarieren.
- Für spezielle Parameter (beispielsweise `pid`) werden explizite `PluginQueryParameterDescriptor`s ergänzt.
- Der `post`-Helper setzt standardmäßig `application/json` und ein Body-Limit von 2 MiB (`JSON_BODY_LIMIT`). Wo sinnvoll, werden Request-Body-Beschreibung und Beispiel ergänzt.
- Ein eigenes Body-Limit muss mindestens 1 Byte und maximal 64 MiB (`MAX_PLUGIN_REQUEST_BODY_BYTES`) betragen.
- Lange oder strukturierte Query-Inhalte sollten als multiline markiert werden, damit OpenAPI den Parameter entsprechend beschreibt.

Manifest-Metadaten steuern die dynamische Routenregistrierung und OpenAPI-Erzeugung. Für Plugin-Endpoints darf keine zweite unabhängige Routentabelle in `UserApi` gepflegt werden.

### Endpoint-Autorisierung

Wenn ein Endpoint mehr als die standardmäßige Ressourcen-/Scope-Prüfung benötigt, wird die Autorisierungspolitik explizit gewählt:

- `.permission_checked()` (Standard) prüft Ressource und HTTP-Scope über UMA ohne Prozess-Claim.
- `.authenticated_only()` erfordert eine authentifizierte Backend-Session und überspringt die zusätzliche UMA-Prüfung (Contract v10).
- `.process_scoped()` ergänzt die Prozess-ID aus dem Query-Parameter `pid` im UMA-Claim.
- `.template_scoped()` verwendet `pid` bei `template=true` direkt; andernfalls löst das Backend den zugehörigen Prozess anhand der übergebenen Prozesswert-ID auf.

Die prozess- und vorlagenbezogenen Policies erfordern Contract v11. Ein fehlendes oder nicht auflösbares `pid` wird abgewiesen; die Autorisierung wird nicht aus einer zentralen Endpoint-Blacklist abgeleitet.

## 6. Requests und Responses verarbeiten

Der Host übergibt `PluginEndpointRequest` mit Endpoint-ID, HTTP-Methode, Pfad-/Base-Path-Information, Raw-Query-String, Content-Type, Body-Bytes und `PluginPrincipal`. Ein Rocket-Request oder Browser-Cookie ist darin nicht enthalten.

Der API-Adapter dekodiert Query-String und JSON-Body, validiert Werte, ruft Application-Logik auf und bildet das Ergebnis auf neutrale Responses ab.

Typische Response-Helper:

```rust
PluginEndpointResponse::json(200, &result)
PluginEndpointResponse::no_content()        // HTTP 204, leerer Body
PluginEndpointResponse::redirect(location)  // HTTP 303 mit Location
```

Für erfolgreiche Mutationen ohne Rückgaberepräsentation ist `no_content()` zu verwenden. Ein Anwendungsfehler darf nicht als HTTP 200 mit `null` oder als fehlerförmiger Success-Payload transportiert werden. Fehler werden als `PluginEndpointError` mit HTTP-Status 4xx/5xx zurückgegeben. Host/API validieren die Response anhand des Endpoint-Descriptors: Erfolg ist 2xx oder 303; bei 204 muss der Body leer sein; bei anderen Erfolgsstatus muss der Content-Type zum deklarierten `produces` passen; Fehlerstatus müssen im Bereich 400–599 liegen.

Benutzertext und interne Diagnose sollten getrennt bleiben. Der Fehlervertrag unterstützt stabilen Code, User-Message und optionale Detailinformation. Optional kann `PluginEndpointError::with_display_handling` eine Frontend-Darstellungshilfe ergänzen. `PluginEndpointDisplayHandling` enthält `severity` (`Info`, `Warning`, `Error`) und `behavior` (`Transient`, `Dismissable`, `Permanent`); serialisiert werden die Werte in snake_case. Das Feld fehlt in älteren Payloads und wird weggelassen, wenn es nicht gesetzt ist. Die konkrete Darstellung, Farben, Icons, Interaktion und Timeout-Dauer bleiben Aufgabe des Frontends.

## 7. Datenbank-Capability verwenden

Ein Domain-Plugin mit Datenbankbedarf übernimmt die vom Host bereitgestellte Capability in `on_load_with_host`:

```rust
fn on_load_with_host(&mut self, host: &PluginHostServices) -> bool {
    self.database = host.database;
    self.on_load()
}
```

Application- oder Adapter-Code sendet `DatabaseContracts::DatabaseRequest` über `PluginContracts::ApiContract::with_database_executor`. Über die Grenze gehen ausschließlich typisierte, neutrale Requests/Responses. Das Plugin darf weder von `MolgenDB`, SQLx-/Welds-Treibertypen noch von der Backend-Implementierung `DatabaseExecutor` abhängen.

Der Host erwartet aktuell genau ein DataSource-Plugin pro `PluginHostInstance`. Eine fehlende oder mehrdeutige DataSource führt zu einem Fehler der Datenbank-Capability. Ein geladenes Plugin beweist noch keine erreichbare Datenbank; `/readyz` führt die Abfrage `SELECT 1` aus.

## 8. Identität und sitzungsbezogener Zustand

`PluginPrincipal` enthält die authentifizierten Identitätsfelder und eine opake `session_id`. `UserApi` bildet diese aus dem rohen Session-Token per SHA-256/Base64URL. Plugins erhalten weder Cookie-Rohwert noch Provider-Tokens.

Für sitzungsbezogene Caches ist `on_session_closed(&PluginSessionContext, &PluginCancellation)` zu implementieren und `context.session_id` als Cache-Schlüssel zu verwenden. Bei Logout/Ablauf wird aufgeräumt. Ein Cache sollte nicht nur nach Username indiziert werden: derselbe Benutzer kann mehrere Browser-Sessions besitzen; der Username ist kein Session-Lifecycle-Schlüssel.

`VariantFilter` ist das aktuelle Beispiel. Sein Session-Cache besitzt eine konfigurierbare Idle-TTL sowie Session- und Byte-Grenzen; laufende Einträge werden nicht verdrängt. Beim Session-Close-Callback entfernt er den betreffenden Zustand.

## 9. Cancellation, Concurrency und Unload

ABI V2 unterstützt kooperative Cancellation pro Aufruf. Längere Operationen sollten das Cancellation-Token an sicheren Unterbrechungspunkten prüfen, beispielsweise zwischen Batches oder längeren Teiloperationen. Es darf nicht angenommen werden, dass ein nativer In-Process-Thread sicher erzwungen beendet werden kann.

Der Host verwaltet Admission, Queue, aktive Aufrufe und Plugin-Lifecycle. Beim Unload werden neue Aufrufe abgewiesen, laufende Aufrufe quiesziert, Lifecycle-Callbacks aufgerufen und anschließend Runtime/Bibliothek freigegeben. Ein Timeout eines In-Process-Callbacks fordert Cancellation an; die Runtime bleibt registriert, bis der Callback tatsächlich zurückkehrt. Prozessausführung besitzt eine Worker-Abbruch-/Terminierungseskalation; erzwungene Terminierung wird dennoch als nicht erfolgreiches Unload-Ergebnis gemeldet, weil Cleanup unvollständig sein kann.

Aktuelle Defaultwerte von `PluginRuntimeConfig`:

| Einstellung | Default |
|---|---:|
| Call-Timeout | 30 s |
| Unload-Wartezeit | 10 s |
| Lifecycle-Callback-Timeout | 10 s |
| Host-Worker-Threads | 16 |
| Maximal zugelassene Calls | 32 |
| Queue-Kapazität | 24 |

Im In-Process-Modus wird die effektive Parallelität durch Worker-Threads und Admission begrenzt. Im Process-Modus verarbeitet jeder Worker-Prozess genau einen Top-Level-IPC-Aufruf gleichzeitig; mehrere Worker-Prozesse können parallel arbeiten. `EZF_PLUGIN_PROCESS_WORKERS` legt das Prozess-Minimum fest (Default `1`); `EZF_PLUGIN_PROCESS_MAX_WORKERS` setzt die Obergrenze und entspricht ohne explizite Konfiguration dem Minimum. Ein Wert oberhalb des Minimums ermöglicht automatisches Scale-up. Leerlaufende Worker ohne Session-Affinity-Zuordnung können nach der konfigurierten Idle-Zeit entfernt werden. Requests mit derselben nichtleeren Session-ID bleiben bis zum Session-Close demselben Prozess zugeordnet. Jeder Prozess besitzt eine unabhängige Plugin-Instanz; prozesslokaler Zustand wird nicht geteilt. Ein abgestürzter Worker wird ersetzt; der fehlgeschlagene In-flight-Request wird nicht erneut ausgeführt.

## 10. Bauen, laden und testen

Plugin für Zielplattform bauen:

```bash
cargo build --release -p MyDomainPlugin
```

Die erzeugte Shared Library direkt im konfigurierten Plugin-Root ablegen. Der normale Domain-Loader scannt passende Shared Libraries direkt in diesem Verzeichnis; beliebig tiefe Unterverzeichnisse werden nicht rekursiv entdeckt. Die `database/`-Unterverzeichnis-Konvention gilt für das Laden der DataSource.

Mit dem enthaltenen Testhost lässt sich ein Plugin ohne Start von `BackendSrv` testen:

```bash
cargo build -p PluginTestHost -p PluginWorker
cargo run -p PluginTestHost -- inspect ./target/debug/libmy_domain_plugin.so
cargo run -p PluginTestHost -- call ./target/debug/libmy_domain_plugin.so \
  --request PluginTestHost/examples/request.json --executor in-process
cargo run -p PluginTestHost -- test ./target/debug/libmy_domain_plugin.so \
  --scenario ./PluginTestHost/examples/scenario.json --executor in-process
```

Die CLI verwendet dieselbe `PluginHostInstance`-/Execution-Core-Implementierung wie das Backend. `handle_loaded_endpoint` verzichtet absichtlich auf den Discovery-Fallback und eignet sich damit für deterministische Tests eines einzelnen Plugins. Szenarien können einen deterministischen DatabaseContracts-Mock verwenden oder explizit eine echte DataSource mit `--database-plugin` laden.

Für Prozessmodus müssen Worker-Binary und passendes Sandbox-Profil gebaut/konfiguriert werden. Der Testhost deaktiviert Sandbox-Prüfungen nicht stillschweigend. `EZF_PLUGIN_ALLOW_UNCONFINED=1` ist eine ausdrückliche Entwicklungsoption und keine erzwungene Sandbox.

## 11. Aktuelle Vertragsversionen und Source of Truth

| Versionskennung | Aktueller Wert | Ebene |
|---|---:|---|
| `PLUGIN_CONTRACT_VERSION` | 12 | Logischer Manifest-/API-Vertrag |
| `PLUGIN_ABI_VERSION_V2` | 2 | Binäre Plugin-ABI |
| PluginIpc-Protokoll | 1.0 | Wire-Protokoll zwischen Host und Worker |

Diese Versionsnummern sind unabhängig. Sie dürfen nicht gleichgesetzt oder als austauschbar beschrieben werden. Die SDK-Paketversion `1.0.8` ist die Cargo-Paketversion und nicht die logische Vertragsversion.

Primäre Referenzen:

- `Plugin-Platform/Plugin-SDK/PluginContracts/src/IPlugin.rs`
- `Plugin-Platform/Plugin-SDK/PluginContracts/src/ApiContract.rs`
- `Plugin-Platform/Plugin-SDK/PluginAbi/src/lib.rs`
- `Plugin-Platform/Plugin-SDK/DatabaseContracts/src/lib.rs`
- `Plugin-Platform/PluginHost/src/PluginHostInstance/`
- `Plugin-Platform/PluginHost/src/PluginManager/`
- `Plugin-Platform/PluginTestHost/README.md` und `Plugin-Platform/PluginTestHost/examples/`
- `Plugins/PatientMaster/src/`, `Plugins/ProcessTracker/src/`, `Plugins/VariantFilter/src/`
