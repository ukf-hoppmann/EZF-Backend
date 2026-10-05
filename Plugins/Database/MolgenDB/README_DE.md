# MolgenDB-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../../README_DE.md) · [Datenbank-Plugin-Architektur](../../../docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)

`MolgenDB` ist das technische Microsoft-SQL-Server-Datenquellen-Plugin. Es führt neutrale `DatabaseContracts`-Requests aus und enthält bewusst keine Patienten-/Prozess-/Filter-Application-Modelle.

## Status

| Eigenschaft | Aktueller Wert |
| --- | --- |
| Paket | `MolgenDB` |
| Paketversion | `2.1.0` |
| Plugin-Typ | `DataSource` |
| Bibliothekstyp | Rust `cdylib` |
| Laufzeitname | `MolgenDB` |
| Logischer Vertrag | `7` |
| Stabile ABI | V2 / `InstantiateV2` |
| Datenbanktechnologie | Microsoft SQL Server |

## Architektur

```mermaid
flowchart TB
    App[PatientManager / ProcessTracker / VariantFilter-Adapter] --> Contracts[DatabaseContracts]
    Contracts --> Host[PluginHost]
    Host --> Plugin[MolgenDB]
    Plugin --> LocalDb[MolgenDB-lokale MSSQL-Infrastruktur]
    LocalDb --> Pool[Wiederverwendbarer MSSQL-Client/Pool]
    Pool --> DB[(Microsoft SQL Server)]
```

MolgenDB ist bewusst beschränkt auf:

- Plugin-Lifecycle und Konfigurationsladen
- generische `Query`-/`Execute`-Ausführung
- Bindung typisierter `DatabaseValue`-Parameter
- Dekodierung angeforderter Result-Spalten
- Mapping technischer DB-Fehler auf `DatabaseError`

Patienten-, Prozess-, Filter- und Application-Cache-Verhalten gehört ausdrücklich nicht in dieses Plugin.

## Datenbankvertrag

Das Plugin akzeptiert das neutrale Request-Modell von `DatabaseContracts`:

```text
DatabaseRequest::Query
DatabaseRequest::Execute
```

Queries enthalten SQL-Statement, typisierte Parameter und deklarierte Result-Spalten. Execute-Operationen enthalten SQL-Statement und typisierte Parameter und liefern `rows_affected`.

Damit bleibt die Datenquellenbibliothek unabhängig von ProcessTracker- und VariantFilter-Datenmodellen.

## Connection-Lifecycle

`on_load_with_host()` erhält vom Host den Plugin-Verzeichnispfad, lädt `config.json`, löst Konfigurations-Placeholder über `database.ini` auf und erzeugt die pluginlokale Tokio-Runtime.

Der MSSQL-Connector wird erst bei der ersten Datenbankoperation lazy erzeugt. MolgenDB verwaltet einen wiederverwendbaren, prozesslokalen Connection Pool statt pro Request einen neuen Pool anzulegen.

Beim Unload sorgt `PluginHost` zuerst für Quiescing der zugelassenen Plugin-Calls. Danach schließt `MolgenDB::on_unload()` den MSSQL-Connector und entfernt die Tokio-Runtime, solange die Dynamic Library noch geladen ist.

Die Reihenfolge ist bewusst so gewählt: DB-Worker und Library-Code müssen beendet sein, bevor die DLL entladen wird.

## Konfiguration

Erwartete Staging-Struktur:

```text
deployment/<debug-oder-release>/plugins/database/MolgenDB/
├── libMolgenDB.<ext>
├── config.json
└── database.ini
```

`config.json` enthält unter anderem:

- SQL-Server-Host und Port
- Auth-/TLS-Modus
- Datenbankname
- Name der Placeholder-INI
- Anzahl von Connection-Versuchen
- maximale Poolgröße

Die Repository-Beispiele verwenden unter anderem die Placeholder `USERNAME`, `PASSWORD`, `DBSERVER` und `DATABASENAME` in `database.ini`.

Echte Datenbank-Credentials dürfen nicht in die Versionsverwaltung. Das mitgelieferte Archiv enthält Credential-Material und muss vor Deployment bereinigt werden.

## Caching

MolgenDB ist bewusst cachefrei. Applikationsspezifisches Caching gehört in die Komponente, die die Fachsemantik besitzt, beispielsweise in die VariantFilter-Session-Caches oder spätere Application-Caches.

## Build

```bash
cargo build -p MolgenDB
cargo build -p MolgenDB --release
```

Prüfungen/Tests in einer vollständig ausgestatteten Umgebung:

```bash
cargo check -p MolgenDB --all-targets
cargo test -p MolgenDB
```

Echte Datenbankintegration benötigt eine disposable Nicht-Produktions-SQL-Server-Umgebung.

## Runtime- und ABI-Hinweise

- Datenbank-Calls überschreiten die Dynamic-Library-Grenze über ABI V2 und serialisierte `DatabaseRequest`-Payloads.
- Das Plugin erhält vom Host einen kooperativen Cancellation-Token und soll an sicheren Unterbrechungspunkten darauf reagieren.
- `PluginHost` beendet beliebige DB-Threads nicht gewaltsam.
- Die Library bleibt geladen, bis der Lifecycle sicher abgeschlossen ist.
- Änderungen an ABI-Layout oder Calling Convention benötigen eine neue ABI-Version und ein neues Konstruktorsymbol.

## Quellstruktur

```text
Plugins/Database/MolgenDB/
├── Cargo.toml
├── build.rs
├── README.md
├── README_DE.md
├── config.json
├── database.ini
├── database_*.ini            # Umgebungs-/lokale Beispiele
└── src/
    ├── GenericDatabase.rs
    └── lib.rs
```
