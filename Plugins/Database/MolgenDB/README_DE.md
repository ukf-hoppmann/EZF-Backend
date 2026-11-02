# MolgenDB-DataSource-Plugin

| Eigenschaft | Aktueller Quellstand |
|---|---|
| Cargo-Package | `MolgenDB` |
| Paketversion | `2.1.0` |
| Plugin-Typ | `DataSource` |
| Bibliothekstyp | `cdylib` |
| ABI | Plugin ABI V2 (`2`) |
| Manifest-Vertrag | Version `8` |
| HTTP-Endpunkte | 0 |
| Konkrete Datenbank | Microsoft SQL Server |

`MolgenDB` ist das aktuelle Datenbankprovider-Plugin. Es implementiert die datenbankneutrale `DatabaseContracts`-Capability mit einer pluginlokalen MSSQL-Connection-/Pool-Implementierung. Es ist kein Domain-Plugin und veröffentlicht keine REST-Endpunkte.

## Architektonische Verantwortung

- `DatabaseContracts` definiert portable Request-, Response-, Value- und Error-Typen.
- `PluginHostInstance` wählt das geladene Plugin mit Manifest-Typ `DataSource` aus und vermittelt Datenbank-Requests von Domain-Plugins an dieses Plugin.
- `MolgenDB::execute_database` empfängt einen `DatabaseRequest` und leitet `Query`- oder `Execute`-Operationen weiter.
- `GenericDatabase` bindet typisierte Parameter, führt SQL aus, dekodiert deklarierte Ergebnisspalten und liefert typisierte `DatabaseResponse`-Werte zurück.
- `database::connector` besitzt den MSSQL-spezifischen Client-/Pool-Lifecycle.
- `welds`, `welds-connections` und `tiberius` sind Implementierungsabhängigkeiten und überschreiten nicht die Plugin-Grenze.
- `sqlx` ist zusätzlich in `Cargo.toml` deklariert, wird von der aktuellen Implementierung unter `src/` aber nicht referenziert und gehört nicht zum hier beschriebenen aktiven Connector-Pfad.

## DataSource-Aufrufpfad

```mermaid
flowchart TD
  DOMAIN[PatientMaster / ProcessTracker / VariantFilter] --> CONTRACT["DatabaseContracts<br/>DatabaseRequest"]
  CONTRACT --> CAP["PluginContracts Database Capability<br/>ABI-V2-Callback"]
  CAP --> HOST["PluginHostInstance<br/>DataSource-Auswahl pro Host"]
  HOST --> DS["MolgenDB IPlugin<br/>execute_database"]
  DS --> GEN["GenericDatabase<br/>Parameterbindung und Ergebnisdekodierung"]
  GEN --> CON["database::connector<br/>MssqlClient-Pool"]
  CON --> LIB[Welds / Welds Connections / Tiberius]
  LIB --> DB[(Microsoft SQL Server)]
```

Domain-Plugins rufen MolgenDB nicht namentlich auf und erstellen keinen Datenbank-Client. Sie senden neutrale `DatabaseContracts`-Requests über die vom Host bereitgestellte Capability. Die aktuelle `PluginHostInstance`-Auswahl funktioniert nur, wenn genau eine DataSource registriert ist. Keine oder mehrere DataSources führen zu einem expliziten Fehler.

## Plugin-Lifecycle und Zeitpunkt des Verbindungsaufbaus

`MolgenDb::on_load_with_host` führt folgende Schritte aus:

1. Empfängt das pluginbezogene Verzeichnis über `PluginHostServices`.
2. Liest `config.json` aus diesem Verzeichnis und parst die pluginlokale `Config`.
3. Löst den Pfad zur konfigurierten Placeholder-INI-Datei relativ zum Plugin-Verzeichnis auf.
4. Erzeugt eine Tokio-Multi-Thread-Runtime und markiert das Plugin als geladen.

**Während `on_load_with_host` wird noch kein SQL-Server-Pool aufgebaut.** Der Connector wird lazy durch `establish_connector` beim ersten Datenbank-Request erstellt. Er erzeugt einen `MssqlClient` mit dem konfigurierten `max_poolsize`, prüft die Verbindung über `SELECT 1` und speichert eine Client-Kopie in einem pluginbibliothekslokalen `OnceLock`-/`Mutex`-Zustand. Nachfolgende Requests verwenden diesen Client-/Poolzustand erneut.

Bei `on_unload` entfernt MolgenDB den Connectorzustand und gibt seine Tokio-Runtime frei. Der Host muss aktive Plugin-Calls vor dem Unload auslaufen lassen, damit die Runtime nicht während einer laufenden Plugin-Operation gedroppt wird.

Der Connectorzustand ist ein statischer Zustand innerhalb der geladenen MolgenDB-Bibliothek und kein separat nach `PluginHostInstance` indizierter Pool. Aus der ansonsten pro Host isolierten Plugin-Registry darf daher keine Pool-Isolation pro Host abgeleitet werden.

## Konfigurationsdateien und Placeholder

Im Deployment müssen diese Dateien gemeinsam liegen:

```text
plugins/
└── database/
    └── MolgenDB/
        ├── libMolgenDB.<so|dylib|dll>
        ├── config.json
        └── database.ini
```

Die eingecheckte `config.json` ist eine Vorlage. Werte können `{PLACEHOLDER}`-Tokens enthalten, die aus `database.ini` aufgelöst werden. Aktuell erkannte Token-Namen:

| Token | Config-Feld |
|---|---|
| `USERNAME` | `user` |
| `PASSWORD` | `password` |
| `DBSERVER` | `dbserver` |
| `DATABASENAME` | `database_name` |

Der INI-Parser in `database::config::resolve_placeholder` sucht nach einer Zeile mit `TOKEN|value` und ersetzt das Token im konfigurierten Wert. Ein allgemeines INI-Abschnitts-/Key-Format wird nicht geparst.

### Verwendung der aktuellen Konfigurationsfelder

| Feld in `config.json` | Verhalten in der aktuellen Implementierung |
|---|---|
| `tls` | Ordnet `0`, `1`, `2`, `3` den Tiberius-Verschlüsselungsmodi `Off`, `On`, `NotSupported`, `Required` zu; andere Werte schlagen fehl. |
| `auth_type` | Unterstützt `auto`, `serverauth` und `ntlm` (ohne Beachtung der Groß-/Kleinschreibung). `auto` probiert zuerst SQL-Server-Authentifizierung, dann NTLM. |
| `user`, `password` | Placeholder-aufgelöste Zugangsdaten für die gewählte Authentifizierung. |
| `dbserver`, `port`, `database_name` | Placeholder-aufgelöster Host/Datenbank und konfigurierter Port; ein leerer Port wird zu `1433`. |
| `placeholderinifile` | Wird relativ zum über Host Services erhaltenen Plugin-Verzeichnis aufgelöst. |
| `max_poolsize` | Wird als Poolgröße an `MssqlClient::new` übergeben. |
| `connection_string` | Wird deserialisiert und in `Config` behalten, aber im aktuellen Connector-Aufbau nicht verwendet. |
| `limitation` | Wird deserialisiert und in `Config` behalten, aber im aktuellen Connector-Pfad nicht verwendet. |
| `max_connection_trials` | Wird deserialisiert und in `Config` behalten, aber im aktuellen Connector-Pfad nicht verwendet. Die Verbindungsversuche werden derzeit durch die `auth_type`-Varianten bestimmt, nicht durch dieses Feld. |

Die aktuelle Quellvorlage setzt `port` auf `1433`, `tls` auf `2`, `auth_type` auf `auto` und `max_poolsize` auf `10`. Dies sind Vorlagenwerte und keine Empfehlung für jede Umgebung. Tatsächliche Zugangsdaten gehören weder in Dokumentation noch in eingecheckte Beispielkonfigurationen.

## Datenbank-Request-Vertrag

`GenericDatabase::execute` unterstützt die beiden Varianten von `DatabaseRequest`:

### Query

`QueryRequest` enthält:

- SQL-`statement`;
- typisierte `parameters` (`DatabaseParameter` / `DatabaseValue`);
- geordnete/deklarierte Ergebnisspalten (`ResultColumn` mit `DatabaseType`).

MolgenDB startet eine Transaktion, bindet Parameter, liest Zeilen, dekodiert ausschließlich die deklarierten Ergebnisspalten in typisierte `DatabaseValue`s und committet. Fehler bei Query oder Dekodierung werden als kategorisierte `DatabaseError`s zurückgegeben; bei fehlgeschlagener Dekodierung wird ein Rollback versucht.

### Execute

`ExecuteRequest` enthält ein SQL-Statement und typisierte Parameter. MolgenDB führt das Statement in einer Transaktion aus und liefert nach dem Commit `ExecutionResult { rows_affected }`.

Der Vertrag unterstützt `Bool`, `I16`, `I32`, `I64`, `F32`, `F64`, `Text`, `Bytes`, `Uuid`, `Date`, `Time` und `DateTime`, einschließlich typisierter Null-Werte. Driver-spezifische `MssqlClient`-, Welds-Row- und Tiberius-Typen bleiben innerhalb von MolgenDB.

## Fehler- und Timing-Verhalten

Datenbankfehler werden auf `DatabaseErrorKind` abgebildet: `Unsupported`, `InvalidRequest`, `Connection`, `Query` oder `Decode`. Leere SQL-Statements werden als ungültige Requests abgewiesen. Das Plugin protokolliert Operationsdauer und kategorisierte Fehler. Bei aktiviertem `EZF_DB_TIMING` werden zusätzlich `DB_QUERY_TIMING`-Stufen für Parameterbindung, Transaktionsbeginn, SQL-Ausführung, Dekodierung sowie Commit/Rollback (soweit zutreffend) ausgegeben.

`MolgenDB_TIMING` protokolliert beim Plugin-Load, ob der Schalter `EZF_DB_TIMING` aktiviert war. Der Timing-Schalter wird von den betreffenden Komponenten jeweils einmal über ein lokales `OnceLock` gelesen.

## Build und Tests

Aus dem Repository-Root:

```bash
cargo build -p MolgenDB --locked
cargo test -p MolgenDB --locked
```

Das Package wird als betriebssystemspezifische `cdylib` gebaut. Die aktuellen Build-Skripte legen es unter `deployment/{debug|release}/plugins/database/MolgenDB/` ab und kopieren `config.json` sowie `database.ini` in dasselbe Verzeichnis.

Die Config-/Placeholder-Tests des Plugins benötigen keinen laufenden SQL Server. Backend-Integrationstests, die die bereitgestellte MolgenDB-Bibliothek laden und SQL ausführen, benötigen eine erreichbare Datenbank und die dazu passende pluginlokale Konfiguration.

## Quellstruktur

```text
Plugins/Database/MolgenDB/
├── Cargo.toml
├── build.rs
├── config.json
├── database.ini
└── src/
    ├── lib.rs                 # IPlugin-DataSource-Entry und Lifecycle
    ├── GenericDatabase.rs     # neutrale Query-/Execute-Implementierung
    ├── database/
    │   ├── config.rs          # Config-Parsing und Placeholder-Auflösung
    │   ├── connector.rs       # MSSQL-Pool-/Client-Aufbau und Teardown
    │   └── mod.rs
    └── tests/mod.rs
```

`GenericDatabase` und `database::connector` liegen bewusst innerhalb des DataSource-Plugins. Domain-Plugin-SQL, fachliches Mapping und Filtersemantik verbleiben in den Domain-Plugins, denen diese Fähigkeiten gehören.
