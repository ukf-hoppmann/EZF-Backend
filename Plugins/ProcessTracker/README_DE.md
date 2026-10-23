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
| Logischer Vertrag | `7` |
| Stabile ABI | V2 / `InstantiateV2` |

## Öffentliche Endpunkte

| Methode | Pfad | Endpoint-ID | Zweck |
| --- | --- | --- | --- |
| GET | `/getTreeByProcessId` | `get-tree-by-process-id` | Prozessinstanzen und rekursive Formularbäume nach Prozessdefinition laden |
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


### `GET /getTreeByProcessId`

Der Endpunkt erwartet ausschließlich eine Prozessdefinitions-UUID als `pid` und liefert ein JSON-Array mit allen aktiven Prozessinstanzen dieser Definition. Jede Instanz enthält `process_id`, `process_name`, `process_value_id` und die rekursiv verschachtelten `forms` / `form_fields` / `child_forms`. Die Metadaten `field_options` und `child_form_id` bleiben erhalten; gespeicherte `field_value`-Daten sowie `current_step` werden nicht ausgegeben. Bei keiner passenden aktiven Prozessinstanz wird `[]` zurückgegeben.

Beispiel:

```http
GET /getTreeByProcessId?pid=92817f75-5d2a-4664-8f66-ad150476e37b
```


Die Endpoint-Deskriptoren inklusive Query-/Body-Beschreibung werden im Plugin-Manifest veröffentlicht und von `UserApi` in die kombinierte OpenAPI-Beschreibung übernommen.

## Plugin-Endpoints

Das Manifest veröffentlicht die REST-Endpoint-Verträge direkt; logisches Function-Ownership ist nicht mehr Teil des Pluginvertrags.

Die früheren Function-Namen gehören nicht mehr zum Plugin-Manifest; REST-Auflösung erfolgt ausschließlich über Endpoint-Verträge.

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

## Dispatch-Modell

Legacy Function-/Protocol-Dispatch wurde entfernt. Die REST-Zuordnung erfolgt ausschließlich über die Endpoint-Deskriptoren des Plugin-Manifests.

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
- Legacy Function-/Protocol-Dispatch wurde entfernt; Endpoint-Verträge sind der einzige REST-Dispatch-Vertrag.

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
