# MolgenDB-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../../README_DE.md)

`MolgenDB` ist das Microsoft-SQL-Server-Plugin für die datenbankbezogenen Adapter von
`PatientManager`, `ProcessTracker` und `VariantFilter`. Der produktive Zugriff erfolgt ausschließlich
über die domänenneutrale `DatabaseContracts`-Query-/Execute-Capability. Der frühere
Protocol-/Request-/Repository-Dispatch ist aus dem MolgenDB-Plugin entfernt.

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
    Adapters["PatientManager / ProcessTracker / VariantFilter Adapter"] --> Contracts["DatabaseContracts"]
    Contracts --> Generic["IPlugin::execute_database / GenericDatabase"]
    Generic --> DB[(Microsoft SQL Server)]
```

Der produktive Pfad bindet typisierte Parameter und dekodiert die vom Aufrufer deklarierten
Spalten. MolgenDB enthält keine Protocol-/Request-/Response-/Repository-Dispatchschicht mehr.

`on_load()` liest und parst `config.json`; damit ist noch nicht bewiesen, dass die Datenbank
erreichbar ist. Der Connector wird durch `GenericDatabase::execute()` pro Datenbankoperation
eröffnet.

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

## Aktive Datenbank-Capability

Die fachlichen SQL-Statements und Row-Mappings liegen in den jeweiligen Application-/Adapter-
Schichten. MolgenDB übernimmt nur die generische Datenbankausführung über `DatabaseContracts`.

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

Der bestehende Cache-Invalidierungsmechanismus bleibt für die aktuelle Plugin-Lifecycle-
Implementierung erhalten. Die Cache-Verwaltung ist unabhängig vom früheren Protocol-/Repository-
Dispatch.

## Quellstruktur

```text
Plugins/Database/MolgenDB/
└── src/
    ├── Filtering/             # optionale Filter-/Cache-Hilfen
    ├── InternalData/          # datenbanknahe Modelle für den bestehenden Cache-Zustand
    ├── GenericDatabase.rs     # einzige Datenbankausführung des Plugins
    └── lib.rs                 # Plugin-Lifecycle und IPlugin-Implementierung
```

SQL und fachliche Transformationen werden von den jeweiligen Adaptern innerhalb der
Application-/Infrastructure-Schichten bereitgestellt.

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
- Caches sind weder verteilt noch persistent.
- `Send` und `Sync` werden manuell mit `unsafe` implementiert.
- Die dynamische Grenze verwendet ABI-v1 `InstantiateV1` mit opaker Instanz, C-kompatibler Function-Table, serialisierten Byte-Puffern, expliziter Freigabe der vom Erzeuger allokierten Puffer und Panic-Abschirmung. Das interne Rust-`IPlugin`-Trait überschreitet die Dynamic-Library-Grenze nicht. Der Host hält die Plugin-Library über die gesamte Runtime-Lebensdauer.

## Weiterführende Dokumentation

- [ProcessTracker-Plugin](../../ProcessTracker/README_DE.md)
- [VariantFilter-Plugin](../../VariantFilter/README_DE.md)
- [Domänenneutrale Datenbank-Plugin-Architektur](../../../docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
- [EZF-Backend-Plugin-System](../../../README_DE.md#plugin-system)
