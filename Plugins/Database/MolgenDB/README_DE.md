# MolgenDB-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../../README_DE.md)

`MolgenDB` ist das Microsoft-SQL-Server-Plugin für `ProcessTracker` und `VariantFilter`. Es stellt
derzeit zwei Pfade bereit: den vorhandenen Protocol-/Repository-Dispatch für die meisten
ProcessTracker-Use-Cases und eine domänenneutrale Query-/Execute-Capability für die Adapter von
VariantFilter sowie die migrierten Read-Adapter von ProcessTracker.

## Status

| Eigenschaft          | Wert                                             |
| -------------------- | ------------------------------------------------ |
| Cargo-Paket          | `MolgenDB`                                       |
| Paketversion         | `2.0.0`                                          |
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
flowchart TB
    DomainAdapters["VariantFilter- und ProcessTracker-Adapter"] --> Contracts["DatabaseContracts"]
    Contracts --> Generic["execute_database / GenericDatabase"]
    PT["ProcessTracker"] --> Protocol["Protocol und Repositories"]
    Protocol --> Dispatch["LoadResponse / SaveResponse"]
    Generic --> DB[(Microsoft SQL Server)]
    Dispatch --> DB
```

Der neutrale Pfad bindet Parameter und dekodiert vom Aufrufer deklarierte Spalten, ohne
Domain-Modelle zu importieren. Der Legacy-Pfad bildet weiterhin ProcessTracker-Protokolle auf
gemeinsame Repositories und Transformationen ab. Er bleibt aktiv, bis ProcessTracker schrittweise
migriert wurde.

`on_load()` liest und parst `config.json`; damit ist noch nicht bewiesen, dass die Datenbank
erreichbar ist. Ein Connector wird aufgebaut, wenn einer der beiden Ausführungspfade einen Request
bearbeitet. `domainSetup()` gehört ausschließlich zum Legacy-Protocol-Pfad.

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
| `COREDATAREPO` | `PROCESSLISTTEMPLATES`, `PROCESSLISTBYPATIENTID`, `FORMLISTBYPROCESSID`, `FORMFIELDSBYFORMID`, `RECURSIVEFORMFIELDSBYFORMID`, `FIELDEXTENSION`, `VIEWBYPROCESSID` |
| `RESULTREPO`   | `DATASETEXPORTER`, `VIEWBYPROCESSIDROWCOUNT`                                                                                                                    |

Beide Cache-Modi besitzen denselben öffentlichen Dispatch. Der cachefähige Pfad speichert zusätzlich ausgewählte Patient-Count- und Complex-Patient-Row-Filterergebnisse.
`VIEWBYPROCESSIDROWCOUNT` bleibt hier nur als Kompatibilitätspfad bestehen; der
ProcessTracker-REST-Endpunkt verwendet nun seinen pluginlokalen Adapter über die generische
Datenbank-Capability.
Dasselbe gilt für `VIEWBYPROCESSID`: Der REST-Endpunkt fordert nun ein stabiles normalisiertes
Result-Schema an und setzt die Domain-View innerhalb von ProcessTracker zusammen.
`DATASETEXPORTER` bleibt ebenfalls nur für Kompatibilität erhalten; `UserApi` ruft nun den
ProcessTracker-Endpunkt `/exportDataset` auf.

## Unterstützte Save-Funktionen

| Repository    | User-Funktionen                                                |
| ------------- | -------------------------------------------------------------- |
| `PERSISTREPO` | `FORMBYPATIENTID`, `RECURSIVEFORMBYPATIENTID` |
| `RESULTREPO`  | `DATASETIMPORTER`, `PROCSSTEMPLATEIMPORTER`      |

`PERSISTALLPATIENTSFORANALYSIS` liefert aktuell ein Error-Repository, weil das Analyse-Datenbank-Feature in diesem Projektstand nicht aktiv ist.

Verbliebene Kompatibilitäts-Schreiboperationen laufen über Repository-Transaktionsmakros. Die PatientManager-Patienten-/Benutzerpersistenz erfolgt über den Application-/Infrastructure-Pfad.

## Generische Datenbank-Capability

MolgenDB stellt über `DatabaseContracts` domänenneutrale Query- und Execute-Operationen bereit.
Aufrufer übergeben typisierte Parameter und ein erwartetes Ergebnisschema; MolgenDB liefert
typisierte Zeilen oder die Anzahl betroffener Zeilen zurück. SNV-SQL bleibt in VariantFilter;
SQL und Row-Mapping für Prozess- und Formularlisten sowie direkte und rekursive Formularfeld-,
Field-Extension-, Options- und Value-Queries gehören nun zu ProcessTracker. Diese Fachlogik
gehört nicht in das Datenbank-Plugin.

Die Capability wird als `IPlugin::execute_database` bereitgestellt. Ihre Implementierung in
`src/GenericDatabase.rs` prüft leere Statements, bindet typisierte Werte einschließlich typisierter
`NULL`-Werte, führt die Operation in einer Transaktion aus und bildet Verbindungs-, Query- und
Decode-Fehler auf `DatabaseError` ab. Sie ist eine interne Plugin-Capability und darf nicht als
beliebiges SQL-over-HTTP angeboten werden.

Die [domänenneutrale Datenbank-Plugin-Architektur](../../../docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
dokumentiert Contracts, Zuständigkeiten, Migrationsstand und die Migrationsrichtung für
ProcessTracker.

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
- Der Protocol-/Repository-Pfad wird weiterhin von ProcessTracker benötigt; MolgenDB ist deshalb
  noch nicht vollständig frei von gemeinsamen Domain- und Repository-Typen.
- Im Baum liegen noch inaktive genetische Quelldateien, die nicht mehr zum aktiven MolgenDB-
  Modulgraph gehören. Neue Implementierungen müssen die neutrale Capability verwenden, statt diese
  Dateien wiederzubeleben.

## Weiterführende Dokumentation

- [ProcessTracker-Plugin](../../ProcessTracker/README_DE.md)
- [VariantFilter-Plugin](../../VariantFilter/README_DE.md)
- [Domänenneutrale Datenbank-Plugin-Architektur](../../../docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
- [EZF-Backend-Plugin-System](../../../README_DE.md#plugin-system)
