# Domänenneutrale Datenbank-Plugin-Architektur

[English version](DATABASE_PLUGIN_ARCHITECTURE.md) · [Hauptdokumentation](../README_DE.md)

Dieses Dokument beschreibt die für `VariantFilter` eingeführte Datenbank-Plugin-Grenze und den
aktuellen Migrationsstand von `MolgenDB` und `ProcessTracker`. Das frühere gemeinsame `Entities`-Crate wurde vollständig entfernt; Domänenmodelle liegen jetzt an ihren fachlichen Grenzen. `PatientMaster` ist fachlicher Eigentümer der Patienten-Stammdaten; `UseCases::UserIdentity` bleibt eine separate Applikationsgrenze für die Benutzerpersistenz.

## Ziel

Ein Datenbank-Plugin stellt technische Datenbankfähigkeiten bereit. Es verbindet sich mit einer
Datenbank, bindet Parameter, führt Statements und Transaktionen aus und dekodiert explizit
angeforderte Spalten. Dazu muss es den konsumierenden fachlichen Anwendungsfall nicht kennen.

Der migrierte SNV-Pfad folgt dieser Regel:

- `DatabaseContracts` definiert domänenneutrale Requests, Werte, Ergebnisse und Fehler.
- `IPlugin::execute_database` stellt eine optionale Datenbank-Capability bereit.
- `MolgenDB::GenericDatabase` implementiert diese Capability für Microsoft SQL Server.
- der Molgen-Adapter von `VariantFilter` besitzt SNV-Query und Payload-Extraktion; Laden und Ausführung des Datenbank-Plugins werden an den gemeinsamen Infrastructure-Executor delegiert.
- der Application Service von `VariantFilter` besitzt Validierung, Normalisierung und Cache-Publish.

Beide ProcessTracker-Reads für Prozesslisten, der Prozess-/Formularlisten-Read, der direkte und der
rekursive Formularfeld-Read, der Field-Extension-Read sowie beide Process-View-Reads nutzen die
neutrale Capability. `PatientMaster` besitzt die Use Cases für Patientenliste, Row Count und
Patientenpersistenz einschließlich Query-/Filtersemantik, SQL-Assets und Ergebnis-Mapping im
Domain-Plugin. Der Aufruf nutzt die neutrale Datenbank-Capability über `PluginContracts` und
`DatabaseContracts`; die Patientenfachlichkeit ist kein Infrastructure-eigener Service. Benutzerpersistenz ist davon getrennt: `UseCases::UserIdentity` besitzt den Applikationsvertrag,
`Infrastructure::UserIdentity` stellt den aktiven Adapter bereit. Für noch nicht migrierte Slices
bleiben Legacy-Pfade verfügbar.

## Aktuelle Topologie

```mermaid
flowchart TB
    API["VariantFilter-Endpunkt"] --> Load["SNV-Load-Service"]
    Load --> Port["SnvLoadSource"]
    Port --> Adapter["VariantFilter-Molgen-Adapter"]
    Adapter --> Exec["Infrastructure-Datenbank-Executor"]
    Exec --> Contracts["DatabaseContracts"]
    Contracts --> Generic["MolgenDB GenericDatabase"]
    Generic --> MSSQL[(Microsoft SQL Server)]
    PT["Migrierte ProcessTracker-Reads/Writes"] --> PTAdapter["ProcessTracker-Molgen-Adapter"]
    PTAdapter --> Exec
    PM["PatientMaster-Domain-Plugin"] --> HostCap["PluginHost-HostService-DB-Capability"]
    HostCap --> Exec
    UserIdentity["UseCases::UserIdentity"] --> UserAdapter["Infrastructure::UserIdentity-Adapter"]
    UserAdapter --> Exec
    Remaining["Übrige ProcessTracker Reads/Writes"] --> Legacy["Protocol und Repositories"]
    Legacy --> Molgen["MolgenDB Legacy-Dispatch"]
    Molgen --> MSSQL
```

## Gemeinsame Datenbank-Ausführungsgrenze

`Infrastructure::Datasource::DatabaseExecutor` bleibt die Runtime-Grenze für die Datenbankausführung
der migrierten Adapter von `UserIdentity`, ProcessTracker und VariantFilter. `PatientMaster` greift
über die registrierte Host-Service-Capability des Plugin-Hosts auf dieselbe neutrale Datenbank-
Capability zu. Er kennt
keine konkrete Datenbankimplementierung wie MolgenDB. Beim API-Start lädt der Composition Root die
Datenbank-Plugins unterhalb von `plugins/database` explizit und prüft, dass genau ein DataSource-Plugin
registriert ist. Eine SQL-Server-Verbindungsprobe findet beim Prozessstart bewusst nicht statt; dadurch
kann der API-Prozess bereits starten, bevor der Datenbank-Container bereit ist. `/readyz` bleibt die
Readiness-Prüfung für den laufenden Betrieb und enthält eine echte Datenbankprobe. Solange die Datenbank
nicht erreichbar ist, liefert `/readyz` `503`; nach einem erfolgreichen späteren Probeversuch kann der
Status auf bereit wechseln. Datenbankzugriffe zur Request-Zeit lösen ausschließlich das bereits geladene,
eindeutige Plugin auf,
dessen Manifest `PluginKind::DataSource` deklariert; sie verändern die Plugin-Registry nicht durch
Lazy-Loading. Eigenständige CLI-Einstiegspunkte initialisieren die Datenbank-Capability explizit vor
der Ausführung. Die DataSource-Auswahl wird bei Plugin-Registrierung und -Entfernung vorbereitet;
Requests durchsuchen deshalb nicht erneut alle geladenen Plugins. An der Host-Service-ABI werden
Request-JSON-Bytes direkt weitergereicht. Erfolgreiche Antwort-Bytes werden in hosteigenen Speicher
kopiert; der ursprüngliche ABI-Puffer wird mit dem Allocator des DataSource-Plugins freigegeben. Die
hosteigene Kopie wird ohne Aufbau und erneute Serialisierung des gesamten `DatabaseResponse`-Objektbaums zurückgegeben. Fehlerantworten werden weiterhin in das etablierte
`DatabaseError`-Format normalisiert, Cancellation bleibt an die Plugin-Aufrufgrenze gebunden und jeder
ABI-Puffer wird durch den zuständigen Allocator freigegeben. Die Adapter bleiben für SQL-Aufbau,
Parameter-Mapping und das fachliche Ergebnis-Mapping verantwortlich.

## Verantwortlichkeiten

| Komponente                         | Verantwortlich für                                                                                    | Nicht verantwortlich für                               |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| `DatabaseContracts`                | skalare Typen, Parameter, Query-/Execute-Requests, Resultsets, Ausführungsergebnisse, Datenbankfehler | SNV-, Prozess-, API- oder Cache-Begriffe               |
| `PluginContracts::IPlugin`         | optionale `execute_database`-Capability und deren Unsupported-Default                                 | SQL und Ergebnis-Mapping                               |
| `MolgenDB::GenericDatabase`        | Verbindung, Transaktion, Binding, Ausführung, typisierte Dekodierung                                  | SNV-SQL und Domain-DTOs                                |
| `VariantFilter::Adapters::Molgen`  | SNV-SQL, Kodierung der Patienten-IDs, Ergebnisspalten, Payload-Extraktion                             | Plugin-Laden, Cache-Transaktion und Domain-Validierung |
| `VariantFilter::Application::load` | Request-Prüfung, Load-Ticket, Normalisierung, Modellvalidierung, Cache-Publish                        | Connector-Details                                      |
| `ProcessTracker`                   | Prozess-Use-Cases, SQL und Ergebnis-Mapping in den Adaptern                                           | Laden des Plugins und generische Datenbankausführung   |
| Domänenmodelle                     | liegen in den jeweiligen UseCases bzw. Plugins an ihrer fachlichen Grenze                             | zentrale Legacy-DTO-Sammlung                           |

## Database-Contracts

Das Workspace-Crate `DatabaseContracts` enthält:

- `DatabaseType` und `DatabaseValue` einschließlich typisierter `NULL`-Werte,
- `DatabaseParameter` für positionale Parameter,
- `QueryRequest` mit Statement, Parametern und erwartetem Ergebnisschema,
- `ExecuteRequest` mit Statement und Parametern,
- `ResultSet`, `DatabaseRow` und `DatabaseColumn`,
- `ExecutionResult { rows_affected }`,
- `DatabaseError` mit `Unsupported`, `InvalidRequest`, `Connection`, `Query` und `Decode`.

Der Aufrufer deklariert jede erwartete Ergebnisspalte mit Name und `DatabaseType`. Dadurch kann das
Datenbank-Plugin Zeilen dekodieren, ohne ein fachliches Zeilenmodell zu importieren.

## Plugin-Capability

`PluginContracts/src/IPlugin.rs` definiert:

```rust
fn execute_database(
    &self,
    request: DatabaseRequest,
    cancellation: &PluginCancellation,
) -> Result<DatabaseResponse, DatabaseError>;
```

Die Default-Implementierung liefert `Unsupported`; Plugins ohne Datenbankfunktion benötigen keine
Dummy-Implementierung. `MolgenDb` überschreibt die Methode und delegiert an
`GenericDatabase::execute`.

Die Methode ist Teil der dynamischen Rust-Trait-Object-Grenze. Nach Änderungen an `IPlugin` oder
`DatabaseContracts` müssen Host und Plugins daher gemeinsam neu gebaut und ausgerollt werden.

## Generische Ausführung in MolgenDB

`Plugins/Database/MolgenDB/src/GenericDatabase.rs`:

1. erzeugt den konfigurierten Connector,
2. übersetzt jeden `DatabaseValue` in einen typisierten SQL-Parameter,
3. startet eine Transaktion,
4. führt Query oder Statement aus,
5. dekodiert nur die vom Aufrufer angeforderten Spalten,
6. committed bei Erfolg und versucht bei Query- oder Decode-Fehlern ein Rollback,
7. liefert eine neutrale `DatabaseResponse`.

MolgenDB interpretiert in diesem Pfad weder das Statement noch die fachliche Bedeutung einer
Ergebnisspalte.

## VariantFilter-Adapter und Load-Service

`Plugins/VariantFilter/src/Adapters/Molgen.rs` implementiert den Application-Port
`SnvLoadSource`. Er lädt `Plugins/VariantFilter/sql/snv_loaded.sql`, serialisiert Patienten-IDs in
einen gebundenen Textparameter, fordert eine Spalte `payload: Text` an, ruft
`MolgenDB::execute_database` auf und prüft die Form der Antwort.

Die SQL-Payload ist ein privater Vertrag zwischen diesem Adapter und
`Application::snvloader::normalize_snv_payload`. Sie gehört weder zu MolgenDB noch zu
`DatabaseContracts`.

`Application::load::load_snvs_with` führt den Use Case aus:

1. Owner und Patienten-IDs prüfen,
2. Cache-Load beginnen und Ticket erzeugen,
3. `SnvLoadSource` aufrufen,
4. Payload normalisieren und validieren,
5. bisherigen Cache bei fehlender Analyse erhalten,
6. nur ein vollständiges, gültiges `SnvDataset` publizieren,
7. laufenden Load bei Fehlern abbrechen.

Der aktive Endpunktpfad dekodiert kein `ResultDataRepository`, führt keinen `Any`-Downcast aus und
routet den SNV-Load nicht mehr über `KindOfUserFunction`.

## Migrationsstand

| Änderung                                                            | Stand                           |
| ------------------------------------------------------------------- | ------------------------------- |
| Neutrale Datenbank-Contracts                                        | aktiv                           |
| Generische Query-/Execute-Capability in MolgenDB                    | aktiv                           |
| VariantFilter-Molgen-Adapter                                        | aktiv                           |
| SNV-Load-Application-Service                                        | aktiv                           |
| `SNVLOAD` und `SNVCACHE` aus globalem `KindOfUserFunction` entfernt | abgeschlossen                   |
| SNV-Route aus aktivem MolgenDB-Modulgraph entfernt                  | abgeschlossen                   |
| ProcessTracker-Read der Template-Liste                              | neutraler Adapter aktiv         |
| ProcessTracker-Read der Patientenprozessliste                       | neutraler Adapter aktiv         |
| ProcessTracker-Read der Prozess-/Formularliste                      | neutraler Adapter aktiv         |
| ProcessTracker-Read der Formularfelder                              | neutraler Adapter aktiv         |
| ProcessTracker-Read der rekursiven Formularfelder                   | neutraler Adapter aktiv         |
| ProcessTracker-Read der Field-Extensions                            | neutraler Adapter aktiv         |
| ProcessTracker-Read des Process-View-Row-Counts                     | neutraler Adapter aktiv         |
| ProcessTracker-Read der Process-View                                | neutraler Adapter aktiv         |
| ProcessTracker-Dataset-Export                                       | neutraler Adapter aktiv         |
| Übrige ProcessTracker-Umstellung                                    | offen; Legacy-Pfad bleibt aktiv |
| Alle inaktiven SNV-Legacy-Dateien physisch löschen                  | abgeschlossen                   |

Die migrierten REST-Endpunkte verwenden weder `PROCESSLISTTEMPLATES` noch
`PROCESSLISTBYPATIENTID`, `FORMLISTBYPROCESSID`, `FORMFIELDSBYFORMID`,
`RECURSIVEFORMFIELDSBYFORMID`, `FIELDEXTENSION`, `VIEWBYPROCESSIDROWCOUNT`,
`VIEWBYPROCESSID` oder `DATASETEXPORTER`; alle neun alten Dispatches bleiben vorübergehend
für funktionsbasierte Kompatibilitätsaufrufe kompiliert. Die frühere VariantFilter-Protocol-
Implementierung wurde physisch entfernt. Für SNV ist dort nur noch der endpoint-lokale
Application-Service mit seinem Molgen-Adapter vorhanden. Die alte genetische Transformation in
MolgenDB bleibt als separates Legacy-Artefakt bestehen, bis die entsprechende Datenbankseite
bereinigt wird.

## Regeln für neue datenbankgestützte Use Cases

1. Application-Port im konsumierenden Domain-Plugin definieren.
2. Fachliches SQL und Ergebnisinterpretation in einem Domain-eigenen Adapter halten.
3. Eingaben in typisierte `DatabaseParameter` übersetzen.
4. Jede erwartete Ergebnisspalte explizit deklarieren.
5. `execute_database` über die vom `PluginHostInstance` bereitgestellte Database-Capability aufrufen.
6. Response-Variante, Zeilenanzahl, Spaltenname, Typ und `NULL`-Behandlung prüfen.
7. Neutrale Antwort an der Adaptergrenze in einen Application-Typ übersetzen.
8. API-, Cache- und Domain-Orchestrierung im Application Service belassen.
9. Keinen globalen `KindOfUserFunction` nur für einen pluginlokalen Endpunkt ergänzen.

Fachliches SQL muss von vertrauenswürdigem Anwendungscode ausgewählt werden;
`execute_database` ist eine interne Capability und kein allgemeiner SQL-over-HTTP-Endpunkt.

## Migrationsrichtung für ProcessTracker

ProcessTracker kann schrittweise migriert werden:

1. einen ProcessTracker-Use-Case auswählen,
2. einen pluginlokalen Application-Port definieren,
3. SQL und Mapping in einen ProcessTracker-seitigen Molgen-Adapter verschieben,
4. die neutrale Datenbank-Capability aufrufen,
5. die zugehörige Protocol-/Repository-Kopplung entfernen,
6. die alte MolgenDB-Transformation erst nach erfolgreichen Regressionstests löschen.

Der aktuelle Protocol-Pfad muss dokumentiert und funktionsfähig bleiben, bis sein letzter
Konsument migriert wurde.

## Verifikation

```bash
cargo test -p DatabaseContracts
cargo test -p VariantFilter
cargo check -p MolgenDB --all-targets
cargo check -p ProcessTracker --all-targets
```

Integrationstests sollten zusätzlich Parameterbindung und privaten VariantFilter-Payload-Vertrag
gegen eine dedizierte Nicht-Produktions-MSSQL-Datenbank prüfen.

## Relevante Dateien

| Zweck                                        | Pfad                                               |
| -------------------------------------------- | -------------------------------------------------- |
| Neutrale Contracts                           | `DatabaseContracts/src/lib.rs`                     |
| Plugin-Capability                            | `PluginContracts/src/IPlugin.rs`                   |
| Generische MSSQL-Ausführung                  | `Plugins/Database/MolgenDB/src/GenericDatabase.rs` |
| MolgenDB-Capability-Implementierung          | `Plugins/Database/MolgenDB/src/lib.rs`             |
| VariantFilter-Port und Load-Service          | `Plugins/VariantFilter/src/Application/load.rs`    |
| VariantFilter-Molgen-Adapter                 | `Plugins/VariantFilter/src/Adapters/Molgen.rs`     |
| VariantFilter-eigenes SQL                    | `Plugins/VariantFilter/sql/snv_loaded.sql`         |
| ProcessTracker-Ports und -Services für Reads | `Plugins/ProcessTracker/src/Application/`          |
| ProcessTracker-Molgen-Adapter                | `Plugins/ProcessTracker/src/Adapters/`             |
| ProcessTracker-eigenes SQL                   | `Plugins/ProcessTracker/sql/`                      |
