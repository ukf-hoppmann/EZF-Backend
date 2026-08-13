# MolgenDB-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../../README_DE.md)

`MolgenDB` ist das Microsoft-SQL-Server-Plugin der aktuellen `ProcessTracker`-Protokolle und der SNV-Quelle von `VariantFilter`. Es wandelt Datenbankrequests in Repository-Responses um, führt Lese- und Schreibtransformationen aus und kann ausgewählte gefilterte Resultsets prozesslokal cachen.

## Status

| Eigenschaft          | Wert                                             |
| -------------------- | ------------------------------------------------ |
| Cargo-Paket          | `MolgenDB`                                       |
| Paketversion         | `3.0.14`                                         |
| Plugin-Art           | Datenbank-/Data-Source-Plugin                    |
| Bibliothekstyp       | Rust-`cdylib`                                    |
| Laufzeitname         | `MolgenDB`                                       |
| Datenbank            | Microsoft SQL Server                             |
| Default-Feature      | `support_cache`                                  |
| Alternatives Feature | `no_cache_support`                               |
| Laufzeitverzeichnis  | `deployment/<profil>/plugins/database/MolgenDB/` |

Genau ein Cache-Feature muss aktiv sein. Ein Build mit beiden oder mit keinem der Features wird zur Compile-Zeit abgelehnt.

## Architektur

```mermaid
flowchart LR
    Domain[ProcessTracker oder VariantFilter-Source]
    Protocol[Datenbank-Protocol]
    Plugin[MolgenDB]
    Request[BuildDatabaseRequestHandler]
    Connector[MSSQL-Connector]
    Load[LoadResponse]
    Save[SaveResponse]
    SQL[Eingebettetes SQL und Transformationen]
    DB[(Microsoft SQL Server)]
    Repo[Core-/Result-/Persist-/Error-Repository]

    Domain --> Protocol --> Plugin
    Plugin --> Request
    Plugin --> Connector --> DB
    Request --> Load
    Request --> Save
    Load --> SQL --> DB
    Save --> SQL --> DB
    Load --> Repo
    Save --> Repo
```

`on_load()` liest und parst `config.json`; damit ist noch nicht bewiesen, dass die Datenbank erreichbar ist. Der Connector wird beim Ausführen eines Requests in `apply()` aufgebaut. `domainSetup()` wandelt das eingehende `Protocol` in einen Datenbankrequest um.

## Konfigurationsdateien

Neben der gestageten Bibliothek werden beide Dateien erwartet:

```text
deployment/<profil>/plugins/database/MolgenDB/
├── libMolgenDB.<ext>
├── config.json
└── database.ini
```

Bereinigtes Beispiel für `config.json`:

```json
{
  "user": "{USERNAME}",
  "password": "{PASSWORD}",
  "dbserver": "{DBSERVER}",
  "port": "1433",
  "tls": 3,
  "auth_type": "serverauth",
  "connection_string": null,
  "database_name": "{DATABASENAME}",
  "placeholderinifile": "database.ini",
  "limitation": 30,
  "max_connection_trials": 3,
  "max_poolsize": 10
}
```

Bereinigtes Format von `database.ini`:

```text
USERNAME|service_account
PASSWORD|zur-laufzeit-ersetzen
DBSERVER|sql.example.org
DATABASENAME|ezf
```

Der Connector ersetzt die Platzhalter `{USERNAME}`, `{PASSWORD}`, `{DBSERVER}` und `{DATABASENAME}` mit den Werten aus dieser Datei. `database.ini` darf nicht versioniert werden und sollte mit restriktiven Rechten gemountet oder erzeugt werden.

Relevante Felder:

| Feld                    | Bedeutung                                                                                                       |
| ----------------------- | --------------------------------------------------------------------------------------------------------------- |
| `tls`                   | Tiberius-Verschlüsselungsstufe; die Quellkommentare beschreiben `0=Off`, `1=On`, `2=NotSupported`, `3=Required` |
| `auth_type`             | laut Connector-Parser `auto`, SQL-Server-Authentifizierung oder NTLM                                            |
| `connection_string`     | optionale vollständige Connection-String-Angabe; sonst werden Einzelfelder verwendet                            |
| `limitation`            | Standardbegrenzung für Query-/Paging-Verarbeitung                                                               |
| `max_connection_trials` | Anzahl Verbindungsversuche, mindestens eins                                                                     |
| `max_poolsize`          | maximale Poolgröße                                                                                              |

## Unterstützte Load-Funktionen

Der aktive `LoadResponse`-Dispatch unterstützt:

| Repository     | User-Funktionen                                                                                                                                                                  |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `COREDATAREPO` | `PATIENTLIST`, `PROCESSLISTTEMPLATES`, `PROCESSLISTBYPATIENTID`, `FORMLISTBYPROCESSID`, `FORMFIELDSBYFORMID`, `RECURSIVEFORMFIELDSBYFORMID`, `FIELDEXTENSION`, `VIEWBYPROCESSID` |
| `RESULTREPO`   | `SNVLOAD`, `DATASETEXPORTER`, `TABLEROWCOUNT`, `VIEWBYPROCESSIDROWCOUNT`                                                                                                         |

Beide Cache-Modi besitzen denselben öffentlichen Dispatch. Der cachefähige Pfad speichert zusätzlich ausgewählte Patient-Count- und Complex-Patient-Row-Filterergebnisse.

## Unterstützte Save-Funktionen

| Repository    | User-Funktionen                                                |
| ------------- | -------------------------------------------------------------- |
| `PERSISTREPO` | `FORMBYPATIENTID`, `RECURSIVEFORMBYPATIENTID`, `SINGLEPATIENT` |
| `RESULTREPO`  | `DATASETIMPORTER`, `PROCSSTEMPLATEIMPORTER`, `SINGLEUSER`      |

`PERSISTALLPATIENTSFORANALYSIS` liefert aktuell ein Error-Repository, weil das Analyse-Datenbank-Feature in diesem Projektstand nicht aktiv ist.

Schreiboperationen laufen über Repository-Transaktionsmakros und rufen Transformationsmodule für Insert-/Update-Verhalten auf.

## SNV-Source-Pfad

Für `SNVLOAD`:

1. übernimmt das Plugin die angeforderten Patienten-UUIDs;
2. ermittelt es nach der aktuellen temporären Logik eine Analyseauswahl pro Patient;
3. führt es parameterisiertes, read-only SQL gegen die SNV-Tabellen aus;
4. normalisiert es Zeilen in ID-basierte JSON-Maps und Hashwerte fester Breite;
5. liefert es `SnvLoadReadResult { raw_data, selections }` an `VariantFilter`;
6. unterdrückt es `raw_data`, wenn bei einem Patienten keine Analyse gefunden wurde, damit VariantFilter die vorige Cache-Generation erhalten kann.

Die plugin-lokalen Tests prüfen Parametrisierung, read-only SQL-Absicht, deterministische Auswahlreihenfolge, JSON-Normalisierung und Ablehnung ungültiger Hashwerte. Sie öffnen keine reale Datenbankverbindung.

## Cache-Features

Default-Build:

```bash
cargo build -p MolgenDB
```

Explizit mit Cache:

```bash
cargo build -p MolgenDB --no-default-features --features support_cache
```

Ohne Cache:

```bash
cargo build -p MolgenDB --no-default-features --features no_cache_support
```

Der Cache ist prozesslokal und wird nach Benutzer, Funktion, Page/Startrow und Filter-URI indiziert. Sortierung kann Cache-Reuse verhindern; Schreibereignisse invalidieren betroffene Daten.

## SQL- und Transformationsstruktur

```text
Plugins/Database/MolgenDB/
├── sqlscripts/
│   ├── read/                  # eingebettete Select-Queries
│   └── write/                 # Insert-/Update-Queries
└── src/
    ├── DataAccess/            # Reader und eingebettete SQL-Assets
    ├── Filtering/             # optionale Filter-/Result-Caches
    ├── InternalData/          # datenbanknahe Modelle
    ├── Transformation/        # Query- und Schreibtransformationen
    ├── LoadResponse.rs
    ├── SaveResponse.rs
    └── lib.rs
```

## Build, Laufzeitabhängigkeiten und Tests

```bash
cargo check -p MolgenDB --all-targets
cargo test -p MolgenDB
cargo build -p MolgenDB --release
```

Ein Produktionsbuild benötigt die plattformspezifischen SQL-Server-/ODBC-Bibliotheken, Netzwerkzugriff, vertrauenswürdiges TLS-Material und einen Least-Privilege-Datenbankaccount. Live-Integrationstests dürfen nur gegen disposable oder dedizierte Nicht-Produktions-Datenbanken laufen.

## Bekannte Einschränkungen und Sicherheitshinweise

- Das hochgeladene Archiv enthält Datenbankkonfigurationsdateien. Alle dort jemals gespeicherten realen Zugangsdaten müssen als offengelegt behandelt und rotiert werden.
- `on_load()` markiert das Plugin bereits nach erfolgreichem Parsen der Konfiguration als geladen, noch vor einem erfolgreichen Verbindungsversuch.
- Mehrere Request- und Transformationspfade verwenden weiterhin `unwrap()`, `expect()`, `unimplemented!()` oder geleakte Fehlerstrings. Fehlerhafte Eingaben können dadurch zu Panic oder Speicherleck statt zu einem typisierten Fehler führen.
- Caches sind weder verteilt noch persistent.
- `Send` und `Sync` werden manuell mit `unsafe` implementiert.
- Die Grenzen der gemeinsamen Rust-Trait-Object-ABI und der Plugin-Library-Lebensdauer aus der Haupt-README gelten weiterhin.

## Weiterführende Dokumentation

- [ProcessTracker-Plugin](../../ProcessTracker/README_DE.md)
- [VariantFilter-Plugin](../../VariantFilter/README_DE.md)
- [EZF-Backend-Plugin-System](../../../README_DE.md#plugin-system)
