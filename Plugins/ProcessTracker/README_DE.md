# ProcessTracker-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md) · [Datenbank-Plugin-Architektur](../../docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)

`ProcessTracker` ist das Domain-Plugin für Prozesse, Formulare, Views und Dataset-Import/Export. Die aktuelle öffentliche API ist manifestbasiert und framework-neutral; Rocket-Routen und Authentifizierung bleiben in `UserApi`.

## Status

| Eigenschaft | Aktueller Wert |
| --- | --- |
| Paket | `ProcessTracker` |
| Paketversion | `2.0.0` |
| Plugin-Typ | `Domain` |
| Bibliothekstyp | Rust `cdylib` |
| Laufzeitname | `ProcessTracker` |
| Plugin-spezifische Konfiguration | keine |
| Aktuelles Datenbankziel | `MolgenDB` |
| Logischer Vertrag | `6` |
| Stabile ABI | V2 / `InstantiateV2` |

## Öffentliche Endpunkte

| Methode | Pfad | Endpoint-ID | Zweck |
| --- | --- | --- | --- |
| GET | `/getProcessListById` | `get-process-list-by-id` | Prozessvorlagen oder Patientenprozesse |
| GET | `/getProcessById` | `get-process-by-id` | einzelne Vorlage oder Prozessinstanz |
| GET | `/getFormById` | `get-form-by-id` | einzelnes Template oder Prozessformular |
| GET | `/getRecursiveFormById` | `get-recursive-form-by-id` | rekursive Child-Formulare |
| GET | `/getFieldExtension` | `get-field-extension` | dynamische Field-Extension-Werte |
| GET | `/getViewByProcessIdRowCount` | `get-view-row-count` | Row-Count einer Process-View |
| GET | `/getViewByProcessId` | `get-view` | prozessbezogene Patientensicht |
| POST | `/persistProcessTemplate` | `persist-process-template` | Prozess-Template speichern |
| POST | `/persistProcessForm` | `persist-process-form` | Prozessformular speichern |
| POST | `/persistRecursiveProcessForm` | `persist-recursive-process-form` | rekursive Formdaten speichern |
| POST | `/exportDataset` | `export-dataset` | Prozessdataset exportieren |
| POST | `/importDataset` | `import-dataset` | Prozessdataset importieren |

Die Endpoint-Deskriptoren inklusive Query-/Body-Beschreibung werden im Plugin-Manifest veröffentlicht und von `UserApi` in die kombinierte OpenAPI-Beschreibung übernommen.

## Plugin-Funktionen und Kompatibilität

Das Manifest veröffentlicht weiterhin logische Function-Ownerships für Kompatibilitätskonsumenten:

```text
GetTemplateProcessList
GetFormListByProcessId
GetFormFieldsByFormId
GetRecursiveFormFieldsByFormId
GetFieldExtension
GetProcessListByPatientId
GetViewByProcessIdRowCount
GetViewByProcessId
DatasetExporter
PersistProcessForm
PersistRecursiveProcessForm
ProcessTemplateImporter
DatasetImporter
```

Diese Namen bleiben erhalten, weil noch nicht alle älteren Function-basierten Konsumenten entfernt wurden. **Der Legacy-Kompatibilitätspfad bleibt vorerst bestehen.**

Die oben genannten REST-Pfade laufen für die bereits migrierten Reads/Views und den Export über lokale ProcessTracker-Application-Services. Das weitere Aufräumen erfolgt bewusst später.

## Architektur

```mermaid
flowchart LR
    API[UserApi] --> PT[ProcessTracker]
    PT --> App[ProcessTracker Application Services]
    App --> Adapter[ProcessTracker DB-Adapter]
    Adapter --> Contracts[DatabaseContracts]
    Contracts --> Host[PluginHost]
    Host --> MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
```

Das Plugin kennt Rocket nicht. Es erhält bereits authentifizierte `PluginEndpointRequest`-Daten sowie einen bereinigten `PluginPrincipal` aus der Host-Schicht.

## Datenbankgrenze

Die migrierten Adapter in `src/Adapters/Reading` und `src/Adapters/Writing` besitzen das ProcessTracker-spezifische SQL und Mapping. Sie fordern über `DatabaseContracts` nur die benötigten Spalten an und rufen `IPlugin::execute_database` auf.

Das Datenbank-Plugin sieht ausschließlich neutrale Datenbank-Requests. ProcessTracker-Domainmodelle sowie SQL-zu-Domain-Mapping bleiben in ProcessTracker.

Wo erforderlich bleibt Response-Kompatibilität erhalten. Die Recursive-Form-Application-Logik kann beispielsweise weiterhin die bisherige One-Element-List-Semantik reproduzieren.

## Verbleibender Legacy-Pfad

Der Legacy Function-/Protocol-Dispatch wurde **noch nicht entfernt**. Er bleibt für ältere interne Aufrufer verfügbar, während die Migration schrittweise fortgesetzt wird.

Das gewünschte Aufräummuster ist:

```text
REST/Application-Flow migrieren
        -> Parität prüfen
        -> verbleibende interne Consumer migrieren
        -> Kompatibilitäts-Consumer entfernen
        -> Legacy-Dispatch entfernen
```

So bleibt die aktuelle Produktivfunktionalität erhalten, während die Architektur schrittweise bereinigt wird.

## Laufzeitstruktur

ProcessTracker besitzt keine eigene Runtime-Konfigurationsdatei. Erwartete Staging-Struktur:

```text
deployment/<debug-oder-release>/plugins/
├── libProcessTracker.<ext>
└── database/
    └── MolgenDB/
        ├── libMolgenDB.<ext>
        ├── config.json
        └── database.ini
```

## Build

```bash
cargo build -p ProcessTracker
cargo build -p ProcessTracker --release
```

Über die Repository-Staging-Skripte:

```bash
./run_make_dev.sh
./run_make.sh
```

Die Skripte kopieren bzw. verschieben die Plugin-Bibliothek in das passende Deployment-Profil.

## Tests

Die aktuellen Tests decken die migrierten Application-Services, Result-Mapping, typisierte Datenbankparameter, erwartete Result-Schemata und migrationsspezifisches Verhalten ab.

Sinnvolle Befehle:

```bash
cargo test -p ProcessTracker
cargo check -p ProcessTracker --all-targets
```

Echte Datenbankausführung benötigt eine Nicht-Produktions-Integrationsumgebung mit SQL Server.

## Sicherheits- und Laufzeithinweise

- Authentifizierung und Autorisierung sind Aufgaben des Hosts; das Plugin erhält weder Keycloak-Secrets noch das rohe Browser-Session-Cookie.
- Plugin-Calls überschreiten die ABI-Grenze über serialisierte C-kompatible Payloads und unterliegen Timeout-/Concurrency-Limits des Hosts.
- `on_unload` wird erst nach dem Quiescing aktiver Calls durch `PluginHost` ausgeführt.
- Die Auswahl der Datenbank-Capability erfolgt über Manifest/Capability; die aktuellen ProcessTracker-Adapter sind jedoch explizit für `MolgenDB` gebaut.
- Die Legacy Function-/Protocol-Kompatibilität bleibt bewusst erhalten.

## Quellstruktur

```text
Plugins/ProcessTracker/
├── Cargo.toml
├── build.rs
├── README.md
├── README_DE.md
├── sql/
└── src/
    ├── Api/            # Manifest + Endpoint-Dispatch
    ├── Adapters/       # DB-spezifisches ProcessTracker-Mapping
    ├── Application/    # lokale Application-Services / Ports
    ├── Support/
    └── lib.rs          # Plugin-Einstiegspunkt
```
