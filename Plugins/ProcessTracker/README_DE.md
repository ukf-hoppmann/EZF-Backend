# ProcessTracker-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md)

`ProcessTracker` ist das primäre Domain-Routing-Plugin der eingecheckten Deployment-Konfiguration. Es übersetzt konfigurierte Funktionsnamen in interne `Protocol`-Objekte und delegiert datenbankgestützte Requests an das Plugin `MolgenDB`.

## Status

| Eigenschaft                             | Wert                                                                                            |
| --------------------------------------- | ----------------------------------------------------------------------------------------------- |
| Cargo-Paket                             | `ProcessTracker`                                                                                |
| Paketversion                            | `1.0.2`                                                                                         |
| Plugin-Art                              | Domain-/Orchestrierungs-Plugin                                                                  |
| Bibliothekstyp                          | Rust-`cdylib`                                                                                   |
| Laufzeitname                            | `ProcessTracker`                                                                                |
| Plugin-spezifische Konfigurationsdatei  | keine                                                                                           |
| Aktuelles Mapping                       | alle Prozess-/Formular-/View-/Import-/Export-Einträge in jeder eingecheckten Hauptkonfiguration |
| Durch die Builder ausgewählte Datenbank | `MolgenDB`                                                                                      |

## Architektur

```mermaid
sequenceDiagram
    autonumber
    participant API as UserApi / ApiCalls
    participant PM as PluginManager
    participant PT as ProcessTracker-Klon
    participant MDB as MolgenDB-Plugin
    participant DB as Microsoft SQL Server

    API->>PM: apply_plugin(function, params)
    PM->>PT: buildProtocol(function, params)
    PT->>PT: MolgenDB|Originalparameter erzeugen
    PT->>PM: MolgenDB auflösen/laden
    PM->>MDB: domainSetup(bereinigtes Protocol)
    PT->>MDB: apply(user)
    MDB->>DB: Load oder Save
    DB-->>MDB: Zeilen / Transaktionsergebnis
    MDB-->>PT: Repository-Response
    PT-->>API: IResponse
```

Alle plugin-spezifischen Builder im aktuellen Quellstand verwenden `KindOfDataAccessType::DATABASE`. Der Builder stellt dem ursprünglichen Parameterstring `MolgenDB|` voran. `domainSetup()` trennt einmal am Zeichen `|`, verwendet den ersten Teil als Namen des Datenbank-Plugins, entfernt das Präfix und reicht das verbleibende Protocol an das Datenbank-Plugin weiter.

Unbekannte Funktionsnamen werden an `GeneralFunctionFactory` delegiert. Diese kann gemeinsame Datenbank- oder Datei-Protokolle erzeugen.

## Unterstützte Protocol-Funktionen

| Konfigurierte Funktion           | Interne User-Funktion           | Repository     | Operation | Datenbank  |
| -------------------------------- | ------------------------------- | -------------- | --------- | ---------- |
| `GetTemplateProcessList`         | `PROCESSLISTTEMPLATES`          | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetFormListByProcessId`         | `FORMLISTBYPROCESSID`           | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetFormFieldsByFormId`          | `FORMFIELDSBYFORMID`            | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetRecursiveFormFieldsByFormId` | `RECURSIVEFORMFIELDSBYFORMID`   | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetFieldExtension`              | `FIELDEXTENSION`                | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetProcessListByPatientId`      | `PROCESSLISTBYPATIENTID`        | `COREDATAREPO` | Load      | `MolgenDB` |
| `GetViewByProcessIdRowCount`     | `VIEWBYPROCESSIDROWCOUNT`       | `RESULTREPO`   | Load      | `MolgenDB` |
| `GetViewByProcessId`             | `VIEWBYPROCESSID`               | `COREDATAREPO` | Load      | `MolgenDB` |
| `DatasetExporter`                | `DATASETEXPORTER`               | `RESULTREPO`   | Load      | `MolgenDB` |
| `PersistProcessForm`             | `FORMBYPATIENTID`               | `PERSISTREPO`  | Save      | `MolgenDB` |
| `PersistRecursiveProcessForm`    | `RECURSIVEFORMBYPATIENTID`      | `PERSISTREPO`  | Save      | `MolgenDB` |
| `ProcessTemplateImporter`        | `PROCSSTEMPLATEIMPORTER`        | `RESULTREPO`   | Save      | `MolgenDB` |
| `DatasetImporter`                | `DATASETIMPORTER`               | `RESULTREPO`   | Save      | `MolgenDB` |
| `PersistAllPatientsForAnalysis`  | `PERSISTALLPATIENTSFORANALYSIS` | `PERSISTREPO`  | Save      | `MolgenDB` |

`PersistAllPatientsForAnalysis` wird geroutet, aber die aktuelle `MolgenDB`-Implementierung liefert einen Fehler, dass das Analyse-Datenbank-Feature nicht aktiviert ist.

## Mapping in der Hauptkonfiguration

Eine Funktion ist über dieses Plugin nur erreichbar, wenn sie in `function_modules` gemappt ist:

```json
{
  "function_modules": [
    [{ "key": "GetTemplateProcessList" }, "ProcessTracker"],
    [{ "key": "GetViewByProcessId" }, "ProcessTracker"],
    [{ "key": "PersistProcessForm" }, "ProcessTracker"],
    [{ "key": "DatasetImporter" }, "ProcessTracker"]
  ]
}
```

Die vollständige Liste steht in `Config/config.json`, den umgebungsspezifischen Varianten und `deployment/config.json`.

## Laufzeit- und Verzeichnisstruktur

```text
deployment/<debug-oder-release>/plugins/
├── libProcessTracker.<ext>
└── database/
    └── MolgenDB/
        ├── libMolgenDB.<ext>
        ├── config.json
        └── database.ini
```

`ProcessTracker` besitzt keine eigene Konfigurationsdatei. Die Verbindungskonfiguration liegt beim ausgewählten Datenbank-Plugin.

## Build und Staging

```bash
cargo build -p ProcessTracker
cargo build -p ProcessTracker --release
```

Das vorhandene `make.sh` verschiebt die erzeugte Bibliothek aus `target/<profil>/` nach `deployment/<profil>/plugins/`.

## Tests

Unter `Plugins/ProcessTracker` existieren keine plugin-lokalen Tests. Ergänzt werden sollten gezielte Tests für Function-Factory, Protocol-Felder, Parameterpräfix, Datenbankdelegation, Fehlerweitergabe und parallele Requests.

Sinnvolle Prüfungen:

```bash
cargo check -p ProcessTracker --all-targets
cargo test -p ProcessTracker
cargo test -p MolgenDB
```

Datenbank-Integrationstests benötigen eine disposable Microsoft-SQL-Server-Instanz und Nicht-Produktions-Zugangsdaten.

## Bekannte Einschränkungen und Sicherheitshinweise

- Alle plugin-spezifischen Builder verwenden fest `MolgenDB`; `Onkostar` wird von keinem aktuellen ProcessTracker-Protocol ausgewählt.
- `UserApi::ApiCalls` ruft `ProcessTracker` derzeit über `apply_plugin()` auf. Diese Funktion hält den globalen Plugin-Manager-Mutex, während `ProcessTracker::domainSetup()` und `ProcessTracker::apply()` `MolgenDB` erneut über denselben Manager auflösen. Das ist ein reentrenter Lock-Pfad und kann zu einem Deadlock führen. Vor produktiver Nutzung sollte ein request-lokaler Klon oder ein anderes Design für verschachtelte Plugin-Auflösung verwendet werden.
- Das Plugin hält request-spezifischen Datenbank- und Operationszustand. Request-lokales Klonen ist sicherer als eine gemeinsam mutierte Instanz.
- `Send` und `Sync` werden manuell mit `unsafe` zugesichert.
- Dynamische Rust-Trait-Objekte erfordern, dass Host und Plugins mit kompatibler Toolchain und identischem Dependency-Graph gebaut werden.
- Der aktuelle Loader hält den `libloading::Library`-Handle nicht für die Lebensdauer des Plugin-Objekts.

## Quellstruktur

```text
Plugins/ProcessTracker/
├── Cargo.toml
├── build.rs
└── src/
    ├── lib.rs
    └── Functions/
        ├── Builder.rs
        └── mod.rs
```

## Weiterführende Dokumentation

- [EZF-Backend-Plugin-System](../../README_DE.md#plugin-system)
- [MolgenDB-Plugin](../Database/MolgenDB/README_DE.md)
- [Onkostar-Plugin](../Database/Onkostar/README_DE.md)
- [VariantFilter-Plugin](../VariantFilter/README_DE.md)
