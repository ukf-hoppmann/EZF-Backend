# Datenbank-Plugin-Architektur

> Quellstand: 2. November 2026. Dieses Dokument beschreibt die eingecheckte Implementierung. Ein vorgeschlagenes Repository `EZF-Plugin-Platform` wird hier nicht als bereits vorhanden dargestellt.

## 1. Zweck und Zuständigkeiten

Die Datenbank-Plugin-Grenze trennt fachliches Verhalten von konkreter Datenbanktechnik. Domain-Plugins formulieren Datenbankoperationen über `DatabaseContracts`; ein `DataSource`-Plugin führt diese gegen eine konkrete Datenbank aus. Der Host vermittelt die Capability zwischen beiden Seiten.

Die Implementierung unterscheidet zwei Plugin-Arten:

- **Domain** – besitzt fachliche Anwendungsfälle, Domänenmodelle, Validierung und Endpoint-Verhalten. Datenbankzugriffe erfolgen bei Bedarf über die Host-Capability.
- **DataSource** – besitzt den konkreten Datenbanktreiber und implementiert den neutralen Datenbankvertrag. Es ist kein HTTP-/API-Plugin und wird nicht über `/pluginCatalog` veröffentlicht.

Ein Domain-Plugin erhält weder einen SQL-Server-Client noch ORM-Modelle oder MolgenDB-Typen aus dem Backend.

## 2. Laufzeit- und Aufrufpfad

```text
UserApi / Domain-Plugin
        │  DatabaseRequest
        ▼
PluginContracts Database-Capability
        │  Host-Callback / ABI V2
        ▼
PluginHostInstance (Dispatcher dieser Host-Instanz)
        │
        ▼
ausgewähltes DataSource-Plugin
        │
        ▼
Datenbanktreiber / SQL Server
```

Die Datenbank-Capability gehört zu einer `PluginHostInstance`. `PluginHostInstance::with_database_plugin` funktioniert nur, wenn genau ein DataSource-Plugin registriert ist. Bei keinem oder mehreren DataSource-Plugins liefert die Methode einen Fehler. Der Host wählt nicht stillschweigend einen Provider aus.

Eine Host-Instanz besitzt ihr Plugin-Register, ihren Katalog, ihre Datenbank-Capability und ihre Lifecycle-Operationsreservierungen. Unterschiedliche Host-Instanzen können verschiedene Plugin-Verzeichnisse und Callbacks verwenden. Da der ABI-V2-Callback keinen User-Data-Zeiger besitzt, verwendet der Host während eines Plugin-Aufrufs einen threadlokalen Scope mit einer Weak-Referenz auf den zuständigen Host-Dispatcher. Das ist eine begrenzte Aufrufweiterleitung und kein globales Datenbankregister.

Die Backend-Composition-Root registriert den Datenbank-Executor vor dem Laden der Plugins. `Infrastructure::MainSetup::prepare_startup` verbindet den Backend-`DatabaseExecutor` mit der expliziten Host-Instanz. Die Runtime selbst liest weder `ApplicationConfig` noch Umgebungsvariablen.

## 3. DatabaseContracts

Die Verträge liegen unter `Plugin-SDK/DatabaseContracts` und definieren Datenstrukturen, keinen Treiber:

- `DatabaseRequest::Query(QueryRequest)` – SQL-Statement, typisierte Parameter und deklarierte Ergebnisspalten.
- `DatabaseRequest::Execute(ExecuteRequest)` – SQL-Statement und typisierte Parameter.
- `DatabaseResponse::Query(ResultSet)` – Zeilen mit benannten, typisierten `DatabaseValue`s.
- `DatabaseResponse::Execute(ExecutionResult)` – Anzahl betroffener Zeilen.
- `DatabaseError` – Kategorien `Unsupported`, `InvalidRequest`, `Connection`, `Query` und `Decode`.

Unterstützte Datenbanktypen sind `Bool`, `I16`, `I32`, `I64`, `F32`, `F64`, `Text`, `Bytes`, `Uuid`, `Date`, `Time` und `DateTime`, einschließlich typisierter Nullwerte. Die Requests und Responses sind serialisierbar und werden über die ABI-/IPC-Grenze übertragen. Rust-spezifische Treibertypen überschreiten diese Grenze nicht.

Beispiel für einen Query-Aufbau:

```rust
use PluginContracts::DatabaseContracts::{
    DatabaseParameter, DatabaseRequest, DatabaseValue, QueryRequest, ResultColumn, DatabaseType,
};

let request = DatabaseRequest::Query(QueryRequest {
    statement: "SELECT patient_id FROM patient WHERE patient_id = @id".to_owned(),
    parameters: vec![DatabaseParameter::new(DatabaseValue::Uuid(patient_id))],
    columns: vec![ResultColumn::new("patient_id", DatabaseType::Uuid)],
});
```

Die Parametrisierung und das Mapping müssen vom ausgewählten DataSource-Treiber unterstützt werden. Ein Domain-Plugin darf nicht voraussetzen, dass alle Treiber dieselbe SQL-Dialektvariante verwenden.

## 4. Aktuelle DataSource: MolgenDB

`Plugins/Database/MolgenDB` ist die aktuelle DataSource-Implementierung. Das Manifest verwendet `PluginKind::DataSource` und enthält keine HTTP-Endpoints. Das Plugin besitzt den MSSQL-Connector und übersetzt `DatabaseContracts`-Requests in Treiberaufrufe und typisierte Ergebnisse.

Das ausgelieferte Plugin-Verzeichnis enthält die dynamische Bibliothek zusammen mit `config.json` und `database.ini`. Das Plugin ermittelt sein Verzeichnis über Host-Services und löst die Verbindungskonfiguration dort auf. Die Konfiguration kann die Platzhalter `USERNAME`, `PASSWORD`, `DBSERVER` und `DATABASENAME` aus der Datenbank-INI verwenden. Verbindungsdetails gehören nicht in den Domain-Plugin-Vertrag.

Der MSSQL-Connection-Pool wird bei der ersten Datenbankoperation verzögert initialisiert und innerhalb des Plugins wiederverwendet. Beim Unload schließt das Plugin den Connector und gibt seine lokale Tokio-Runtime frei, nachdem der Host aktive Aufrufe beendet hat. Der Pool gehört MolgenDB; er ist kein an Domain-Plugins vererbter globaler Anwendungspool.

## 5. Laden und Readiness

Das Datenbank-Plugin-Verzeichnis ist `<plugin_root>/database`. Der Host liest dessen Unterverzeichnisse (sortiert) und lädt aus jedem Unterverzeichnis passende Shared Libraries mit dem normalen plattformspezifischen Plugin-Loader. Die erwartete Struktur ist beispielsweise:

```text
plugins/
├── PatientMaster.<Shared-Library-Endung>
├── ProcessTracker.<Shared-Library-Endung>
├── VariantFilter.<Shared-Library-Endung>
└── database/
    └── MolgenDB/
        ├── MolgenDB.<Shared-Library-Endung>
        ├── config.json
        └── database.ini
```

Der Bibliotheksname ist abhängig von Plattform und Build. Domain-Plugins werden aus dem konfigurierten Plugin-Root geladen; Datenbank-Plugins aus den Unterverzeichnissen von `database`.

Der Startvorgang unterscheidet Plugin-Komposition und tatsächliche Datenbankverbindung:

1. API-/Domain-Plugins werden mit der aktuellen optionalen Load-Policy geladen.
2. DataSource-Plugins werden aus `<plugin_root>/database` geladen.
3. Für die Komposition muss genau ein DataSource-Plugin ausgewählt werden können. Kein oder mehrere Provider sind ein Kompositionsfehler.
4. Der Start validiert die benötigten API-Endpoints und den Gesundheitszustand ihrer Plugin-Eigentümer.
5. Beim Start wird bewusst **keine** SQL-Verbindungsprobe ausgeführt. Dadurch kann der Backend-Prozess starten, während SQL Server noch initialisiert.
6. `/readyz` ruft `PluginHostInstance::check_database_readiness` auf. Diese Methode führt `SELECT 1` aus und erwartet genau eine Ergebniszeile. Bis die Abfrage erfolgreich ist, liefert `/readyz` HTTP `503`.

Eine nicht ladbare DataSource-Bibliothek ist nicht dasselbe wie ein vorübergehend nicht erreichbarer SQL Server: Ersteres ist ein Start-/Kompositionsproblem, Letzteres wird über Readiness abgebildet und kann sich ohne Backend-Neustart erholen.

## 6. Verwendung in Domain-Plugins

Ein Domain-Plugin erhält die optionale Datenbank-Capability in `IPlugin::on_load_with_host` und speichert die übergebene `PluginDatabaseCapability` in seiner Instanz. Seine Endpoint-/Application-Schicht verwendet `with_database_executor` und arbeitet ausschließlich mit den neutralen Datenbankvertragstypen.

Aktuelle Beispiele:

- `PatientMaster` speichert die Capability für Patientensuche, Zeilenzählung und Persistierung.
- `ProcessTracker` verwendet sie für Prozess-/Formularabfragen und Persistierung.
- `VariantFilter` nutzt sie zum Laden und Filtern von SNV-Daten und besitzt zusätzlich einen sitzungsbezogenen Cache.

Der Host muss die Capability vor dem Plugin-Laden bereitstellen. Fehlt sie, muss das Plugin einen expliziten Fehler melden. Es darf nicht auf Backend-Interna zugreifen oder selbst einen konkurrierenden Connection-Pool aufbauen.

## 7. Invarianten

- Im aktuellen Kompositionsmodell gibt es pro `PluginHostInstance` genau eine ausgewählte DataSource.
- `DatabaseContracts` ist datenbankneutral; `MolgenDB` ist eine Implementierung und keine Vertragsabhängigkeit der Domain-Plugins.
- Die DataSource wird nicht als REST-Route gemountet und fehlt im `/pluginCatalog`.
- Domain-Plugins erhalten über die Datenbank-Capability keine Browser-Cookies oder Identity-Provider-Tokens.
- Query-Parameter sind gebundene Werte und keine Verkettung ungeprüfter Benutzereingaben.
- `/readyz` prüft eine echte Datenbankabfrage und nicht nur, ob ein DataSource-Manifest geladen wurde.
- Bei Prozessausführung läuft der Datenbankzugriff über den Host-Broker. Domain-Plugins erhalten keine direkte SQL-Verbindung.

## 8. Aktueller SDK-Quellstand und Synchronisationsabweichung

Der eingecheckte Dependency-Graph enthält aktuell eine konkrete Synchronisationsabweichung:

- Das `Plugin-SDK`-Submodul des Parent-Repositories steht auf Commit `2e6567790da42378b5a104d9fa2c334282249f2e`.
- `Plugins/VariantFilter/Cargo.toml` pinnt `PluginContracts` auf SDK-Commit `adb73f66a562ff29152e393a9fa4f4823fd0b740`.
- Die Root-`Cargo.lock` enthält dadurch sowohl lokale Pfad- als auch Git-Identitäten der Packages `PluginContracts`, `DatabaseContracts` und `PluginAbi`.

Das beweist für sich allein noch keine ABI-Inkompatibilität: Die Dynamic-Library-Grenze verwendet die versionierte ABI und serialisierte Vertrags-Payloads. Es bedeutet aber, dass Rust-Crate-Identitäten und Quellrevisionen im aktuellen Workspace nicht vereinheitlicht sind. Dies ist als offene Dependency-Synchronisationsaufgabe zu behandeln. VariantFilter-Pin und Parent-SDK-Submodul sollten in einer separaten Quellcodeänderung gemeinsam angeglichen werden; anschließend sind Lockfile und vollständige Workspace-/Plugin-Tests zu aktualisieren. Diese Dokumentationsänderung verändert die Abhängigkeiten bewusst nicht.

## 9. Quellcode-Referenzen


- `Plugin-SDK/DatabaseContracts/src/lib.rs` – typisierter Datenbankvertrag.
- `Plugin-SDK/PluginContracts/src/ApiContract.rs` – vom Host bereitgestellte Datenbank-Capability.
- `PluginHost/src/PluginHostInstance/database.rs` – DataSource-Auswahl, Laden und `SELECT 1`.
- `PluginHost/src/PluginHostInstance/mod.rs` – hosteigener Datenbank-Dispatcher.
- `Infrastructure/src/Datasource/DatabaseExecutor.rs` – Integration des Backend-Datenbank-Executors.
- `Infrastructure/src/MainSetup.rs` – Registrierung des Callbacks beim Start.
- `Plugins/Database/MolgenDB/src/` – MSSQL-DataSource.
- `Plugins/PatientMaster/src/`, `Plugins/ProcessTracker/src/`, `Plugins/VariantFilter/src/` – Domain-Plugin-Verwendung.
- `UserApi/src/ApiHelper/ApiStartUp.rs` und `UserApi/src/RestApi/StaticApi/mod.rs` – Start- und Readiness-Verhalten.
