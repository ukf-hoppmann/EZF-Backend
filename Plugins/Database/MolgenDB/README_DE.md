# MolgenDB-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../../README_DE.md)

`MolgenDB` ist das Microsoft-SQL-Server-Plugin für den generischen `DatabaseContracts`-Datenbankzugriff.
Die fachlichen SQL-Statements und Row-Mappings verbleiben in den jeweiligen Application-/Adapter-Schichten.

## Architektur

```mermaid
flowchart TB
    Adapters["PatientManager / ProcessTracker / VariantFilter Adapter"] --> Contracts["DatabaseContracts"]
    Contracts --> Plugin["MolgenDB Plugin"]
    Plugin --> Infra["Common MSSQL Connection Factory"]
    Infra --> Pool["langlebiger MssqlClient / Connection Pool"]
    Pool --> DB[(Microsoft SQL Server)]
```

MolgenDB enthält ausschließlich:

- Plugin-Lifecycle und Konfigurationsübernahme
- generische Query-/Execute-Ausführung
- Bindung typisierter `DatabaseValue`-Parameter
- Dekodierung der vom Aufrufer angeforderten Spalten
- Zuordnung von Datenbankfehlern zu `DatabaseError`

MolgenDB enthält ausdrücklich keine Patienten-, Prozess-, Filter- oder Cachemodelle.

## Connection-Lifecycle

Der MSSQL-Client wird bei der ersten Datenbankoperation erzeugt und anschließend von der
MSSQL-Infrastruktur wiederverwendet. `MssqlClient` besitzt intern einen Connection Pool.
Ein erneuter Datenbankzugriff erzeugt damit nicht für jede Operation einen neuen Pool.

`removeConnector()` gibt den langlebigen Client beim Plugin-Unload idempotent frei.

`on_load_with_host()` validiert weiterhin zunächst die Plugin-Konfiguration. Die eigentliche
DB-Verbindung wird lazy beim ersten `execute_database()` aufgebaut.

## Cache

Das frühere MolgenDB-Result-/Filter-Caching wurde vollständig entfernt. Es enthielt
applikationsspezifische Strukturen wie Patientenzählungen, Process-View-Zeilen und
Filterzustände und war nach der Migration der Fachlogik nicht mehr produktiv angebunden.

Ein fachlicher Cache kann bei Bedarf später dort eingeführt werden, wo die zu cachenden Daten
fachlich verantwortet werden, beispielsweise im PatientManager oder ProcessTracker. Der
Datenbankadapter bleibt cachefrei.

## Konfiguration

Neben der gestageten Bibliothek werden im Plugin-Verzeichnis mindestens erwartet:

```text
deployment/<profil>/plugins/database/MolgenDB/
├── libMolgenDB.<ext>
├── config.json
└── database.ini
```

`config.json` enthält die technische MSSQL-Konfiguration. Platzhalter wie `{USERNAME}` oder
`{DBSERVER}` können über `database.ini` zur Laufzeit aufgelöst werden.

## Quellstruktur

```text
Plugins/Database/MolgenDB/
├── Cargo.toml
├── build.rs
├── config.json
└── src/
    ├── GenericDatabase.rs
    └── lib.rs
```

Die frühere Struktur mit `Filtering/`, `InternalData/` und `EnumHelpers.rs` wurde entfernt.

## Build und Tests

```bash
cargo check -p MolgenDB --all-targets
cargo test -p MolgenDB
cargo build -p MolgenDB --release
```

Für Live-DB-Integrationstests sollte ausschließlich eine dedizierte Nicht-Produktionsdatenbank
verwendet werden.
