# Onkostar-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../../README_DE.md)

`Onkostar` ist ein MySQL-basiertes Datenbank-Plugin zum Lesen von Onkostar-Patientenkennungen. Im aktuell aktiven Pfad erzeugt es ein `CoreDataRepository`, dessen Werte `PatientCore.primary_hospital_id` aus der Onkostar-PIZ-Liste befüllt werden.

## Status

| Eigenschaft                                      | Wert                              |
| ------------------------------------------------ | --------------------------------- |
| Cargo-Paket                                      | `Onkostar`                        |
| Paketversion                                     | `3.0.16`                          |
| Plugin-Art                                       | Datenbank-/Data-Source-Plugin     |
| Bibliothekstyp                                   | Rust-`cdylib`                     |
| Laufzeitname                                     | `OnkoStar` gemäß `KindOfDatabase` |
| Datenbank                                        | MySQL-/MariaDB-kompatibler Pfad   |
| Aktive Operation                                 | ausschließlich Load               |
| Aktives Repository                               | ausschließlich `COREDATAREPO`     |
| Durch aktuelle ProcessTracker-Builder ausgewählt | nein                              |

Das Plugin wird gebaut und gestaged, die eingecheckten ProcessTracker-Protocol-Builder wählen jedoch immer `MolgenDB`. Onkostar benötigt deshalb einen eigenen Aufrufer oder neue Protocol-Mappings, bevor es Teil eines regulären API-Requests wird.

## Aktiver Datenfluss

```mermaid
sequenceDiagram
    autonumber
    participant Caller as Aufrufer mit Datenbank-Protocol
    participant O as Onkostar
    participant DB as MySQL
    participant P as PatientReader
    participant R as CoreDataRepository

    Caller->>O: domainSetup(protocol)
    Caller->>O: apply(user)
    O->>DB: in on_load() erzeugten Connector verwenden
    O->>P: loadPizList(limitation)
    P->>DB: Pizlist.sql + optionale Zeit-/ID-Filter
    DB-->>P: Patientenkennungen
    P-->>O: serialisierte Patients-Struktur
    O->>R: PatientCore.primary_hospital_id pro PIZ
    O-->>Caller: LoadResponse
```

`on_load()` liest `config.json`, löst `database.ini` auf und versucht sofort, den MySQL-Connector aufzubauen. Kann die Verbindung nicht erzeugt werden, schlägt das Laden fehl.

`domainSetup()` wandelt das Protocol in einen Datenbankrequest um. `apply()` unterstützt `KindOfOperation::Load`; andere Operationen rufen aktuell `unimplemented!()` auf.

## Konfiguration

Erwartete Laufzeitstruktur:

```text
deployment/<profil>/plugins/database/Onkostar/
├── libOnkostar.<ext>
├── config.json
├── database.ini
└── timestamp.json             # vom Patient-Reader-Pfad verwendet/erzeugt
```

Bereinigtes Beispiel für `config.json`:

```json
{
  "database": "mysql",
  "ssl": "?ssl_mode=required",
  "user": "{USERNAME}",
  "password": "{PASSWORD}",
  "dbserver": "{DBSERVER}",
  "port": "3306",
  "database_name": "{DATABASENAME}",
  "connection_string": null,
  "placeholderinifile": "database.ini",
  "limitation": 200,
  "max_connection_trials": 3,
  "max_poolsize": 10
}
```

Bereinigtes Format von `database.ini`:

```text
USERNAME|service_account
PASSWORD|zur-laufzeit-ersetzen
DBSERVER|mysql.example.org
DATABASENAME|onkostar
```

Diese Datei darf nicht committed werden. Für das aktuelle Leseverhalten sollte ein zur Laufzeit gemountetes Secret mit restriktiven Rechten und einem Least-Privilege-Read-only-Account verwendet werden.

## SQL- und Timestamp-Verhalten

`sqlscripts/Pizlist.sql` erzeugt eine PIZ-Liste aus Patienten-, Prozedur-, Einwilligungs- und Tumorkonferenzdaten. Das SQL enthält Platzhalter für optionale Where-Clause und Limit. Weitere eingebettete Snippets unterstützen Filter nach:

- Patienten-ID;
- Created-Zeitstempel;
- Changed-Zeitstempel;
- Created-or-Changed-Zeiträumen;
- Zeilenlimit.

`PatientReader` verwendet `timestamp.json` im Laufzeitverzeichnis des Plugins für inkrementelle Reads. Der aktive `LoadResponse` ruft `loadPizList(config.limitation, None, connector)` auf und wandelt die Kennungen in `PatientCore`-Einträge um.

## JSON-Schema und inaktive Pfade

`schemes/dbclinicalcore.json` beschreibt eine umfangreichere klinische JSON-Struktur. Der Transformationscode enthält Validierungshelfer dafür. Große Teile der vollständigen patientenbezogenen Payload-Erzeugung sind jedoch auskommentiert oder werden vom aktiven `LoadResponse` nicht aufgerufen. Dokumentiert ist deshalb der tatsächlich aktive PIZ-Listen-zu-`PatientCore`-Pfad und kein vollständiger klinischer Datenexport.

## Build und Staging

```bash
cargo check -p Onkostar --all-targets
cargo build -p Onkostar
cargo build -p Onkostar --release
```

`make.sh` staged die Bibliothek und beide Konfigurationsdateien im Datenbank-Plugin-Verzeichnis. Für den Build werden die von Diesel, SQLx und den eingebetteten Connection-Crates benötigten nativen MySQL-/MariaDB-Entwicklungs- und Laufzeitbibliotheken benötigt.

## Tests

Im hochgeladenen Quellstand existieren keine eigenen Onkostar-Tests. Ergänzt werden sollten Tests für:

- Konfigurationsparsing und Verhalten bei Verbindungsfehlern;
- Erzeugung der SQL-Platzhalter;
- Timestamp-Dateiverarbeitung;
- PIZ-Listen-Transformation;
- leere und fehlerhafte Query-Ergebnisse;
- parallele Requests;
- typisierte Fehler statt Panics bei nicht unterstützten Repositories und Save-Operationen.

Live-Integrationstests dürfen nur gegen eine disposable oder dedizierte Nicht-Produktions-Onkostar-Datenbank laufen.

## Bekannte Einschränkungen und Sicherheitshinweise

- Kein aktueller `function_modules`-/ProcessTracker-Pfad wählt Onkostar aus.
- Nur `Load` und `COREDATAREPO` sind implementiert; andere Operationen oder Repositories verwenden `unimplemented!()` und können panicen.
- Die aktive Response liefert ausschließlich Patientenkennungen und nicht den vollständigen klinischen Payload des Schemas.
- Beim Connector-Setup werden mehrere `unwrap()` für Pfade und Konfigurationsparsing verwendet.
- `apply()` wandelt eine gemeinsam gehaltene Connector-Referenz mit `unsafe` von `*const` nach `*mut` um. Die Sicherheit paralleler Mutation ist nicht nachgewiesen; vor produktiver Nutzung muss Zugriff serialisiert oder Ownership neu entworfen werden.
- `Send` und `Sync` werden manuell mit `unsafe` implementiert.
- Der aktuelle Loader hält den Dynamic-Library-Handle nicht fest; Rust-Trait-Objekte besitzen keine stabile compilerübergreifende ABI.
- Reale Datenbank-Secrets aus Archiv oder Git-Historie müssen rotiert werden.

## Quellstruktur

```text
Plugins/Database/Onkostar/
├── Cargo.toml
├── build.rs
├── config.json
├── database.ini
├── schemes/
│   └── dbclinicalcore.json
├── sqlscripts/
└── src/
    ├── DataAccess/
    ├── InternalData/
    ├── LoadResponse.rs
    └── lib.rs
```

## Weiterführende Dokumentation

- [ProcessTracker-Plugin](../../ProcessTracker/README_DE.md)
- [MolgenDB-Plugin](../MolgenDB/README_DE.md)
- [EZF-Backend-Plugin-System](../../../README_DE.md#plugin-system)
