# VariantFilter-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md)

`VariantFilter` implementiert die sessionbezogene Domain zum Laden und Cachen von SNV-Daten. Das Plugin übernimmt Patienten-UUIDs vom REST-Adapter, liest genetische Rohdaten über `MolgenDB`, validiert und normalisiert das Modell, erzeugt eine Variant-Map und veröffentlicht pro Backend-Session eine In-Memory-Cache-Generation.

## Status

| Eigenschaft                            | Wert                                   |
| -------------------------------------- | -------------------------------------- |
| Cargo-Paket                            | `VariantFilter`                        |
| Paketversion                           | `3.0.14`                               |
| Plugin-Art                             | Domain-Plugin mit prozesslokalem Cache |
| Bibliothekstypen                       | Rust-`rlib` und `cdylib`               |
| Laufzeitname                           | `VariantFilter`                        |
| Unterstützte konfigurierte Funktionen  | `LoadSnvData`, `GetSnvCache`           |
| Plugin-spezifische Konfigurationsdatei | keine                                  |

Die Paketversion liegt derzeit hinter der Workspace-Version. Vor dem nächsten gemeinsamen Release sollte sie angeglichen werden.

`VariantFilter` ist in `Config/config_dev.json`, `Config/config_prod.json` und `Config/config_test.json` gemappt. Es fehlt in `Config/config.json`, `Config/config_dev_swagger.json` und der eingecheckten `deployment/config.json`; diese Konfigurationen können die REST-Operationen ohne beide Mappings nicht ausführen.

## Architektur

```mermaid
flowchart LR
    API[UserApi-SNV-Routen]
    Adapter[ApiCallsForVariantFilter]
    VF[Request-lokaler VariantFilter-Klon]
    Load[LoadSnvData-Operation]
    Source[MolgenSnvSource]
    MDB[MolgenDB-Plugin]
    DB[(Microsoft SQL Server)]
    Model[Validiertes SnvDataset]
    Cache[(InMemorySnvCache\npro Session)]
    Read[GetSnvCache-Operation]

    API --> Adapter
    Adapter --> VF
    VF --> Load
    Load --> Source
    Source --> MDB
    MDB --> DB
    DB --> MDB
    MDB --> Source
    Source --> Load
    Load --> Model
    Model --> Cache
    VF --> Read
    Read --> Cache
```

`ApiCallsForVariantFilter` verwendet `apply_plugin_request_scoped()`. Der Host klont das registrierte Plugin und gibt den Plugin-Manager-Mutex vor Protocol-Setup und Ausführung frei. Das ist erforderlich, weil die Load-Operation während des VariantFilter-Requests `MolgenDB` auflöst.

## REST-Routen

Die Routen werden in `UserApi` kompiliert; eine erfolgreiche Ausführung setzt zusätzlich die `function_modules`-Mappings voraus.

| Methode | Pfad           | Plugin-Funktion | Zweck                                                                           |
| ------- | -------------- | --------------- | ------------------------------------------------------------------------------- |
| `POST`  | `/loadSnvData` | `LoadSnvData`   | Patienten-IDs prüfen, SNV-Daten laden und eine Cache-Generation veröffentlichen |
| `GET`   | `/getSnvCache` | `GetSnvCache`   | diagnostischen SNV-Cache der aktuellen Session liefern                          |

Beispielrequest:

```json
{
  "patient_ids": [
    "00000000-0000-0000-0000-000000000001",
    "00000000-0000-0000-0000-000000000002"
  ]
}
```

Die REST-Schicht lehnt leere und doppelte Patientenlisten ab. Der interne Plugin-Request enthält zusätzlich einen Session-Key und die ID des authentifizierten Benutzers.

## Plugin-Funktionen

| Funktion      | Interne User-Funktion | Repository   | Access-Typ | Operation |
| ------------- | --------------------- | ------------ | ---------- | --------- |
| `LoadSnvData` | `SNVLOAD`             | `RESULTREPO` | `Unknown`  | Load      |
| `GetSnvCache` | `SNVCACHE`            | `RESULTREPO` | `Unknown`  | Load      |

`Unknown` ist hier beabsichtigt: Das Plugin erzeugt eine lokale Operation. `LoadSnvDataOperation` bezieht die Daten anschließend über `MolgenSnvSource`, das explizit ein Datenbank-Protocol für `MolgenDB` erstellt.

Unbekannte Funktionsnamen werden in eine `UnsupportedOperation` überführt, die einen beschreibenden Fehler zurückgibt.

## Load- und Publication-Semantik

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant VF as VariantFilter
    participant S as MolgenSnvSource
    participant M as MolgenDB
    participant Cache as Session-Cache

    C->>VF: patient_ids + Benutzer + Session-Key
    VF->>Cache: begin_load() -> Ticket
    VF->>S: load(user, patient_ids)
    S->>M: SNVLOAD-Datenbank-Protocol
    M-->>S: raw_data + Analysis-Auswahl
    S-->>VF: SnvLoadReadResult
    alt Analyse fehlt für mindestens einen Patienten
        VF->>Cache: abort_load(ticket)
        VF-->>C: status=not_loaded; alte Generation bleibt erhalten
    else Auswahl vollständig und Modell gültig
        VF->>VF: Beziehungen validieren und VariantMap erzeugen
        VF->>Cache: publish(ticket, dataset)
        VF-->>C: status=loaded, load_id, generation, Counts, Warnings
    end
```

Wichtiges Verhalten:

- Ein Cache-Eintrag gehört zu genau einem Session-Key und einem Benutzer.
- Ein neuerer Load-Versuch verhindert, dass ein älterer paralleler Versuch ihn überschreibt.
- Die Veröffentlichung ist atomar: Validierungs- oder Source-Fehler lassen die vorige Generation unverändert.
- Fehlt bei einem Patienten eine ausgewählte Analyse, wird der gesamte Versuch nicht veröffentlicht.
- Die aktuelle Source wählt vorübergehend eine Analyse automatisch und meldet `TEMPORARY_ANALYSIS_AUTO_SELECTION`-Warnungen.
- Die Response enthält ausgewählte Patienten, Variantenanzahl, Annotation-Namen, serialisierte Cache-Größe, Dauer und Warnungen.

## Cache-Modell

`InMemorySnvCache` ist ein prozessglobaler `OnceLock` mit einer mutexgeschützten Map pro Session-Key. Der Sessionzustand enthält neuesten Versuch, aktuelle Generation, aktives Ticket und aktuelles Dataset.

Der Cache ist:

- prozesslokal;
- ausschließlich im Arbeitsspeicher;
- nach einem Neustart verloren;
- nicht zwischen Backend-Replikaten geteilt;
- sessionisoliert und bei Reads gegen den authentifizierten Benutzer geprüft;
- über ein internes `SnvCacheCommand::Clear` bei Session-Cleanup löschbar.

`GET /getSnvCache` liefert validierte Rohdaten und die abgeleitete Variant-Map. Der Quellcode kennzeichnet diesen Endpunkt ausdrücklich als temporären Diagnose-/Integrationsvertrag und nicht als langfristige Filter-API.

## Konfiguration

Beide Mappings müssen in jeder Konfiguration vorhanden sein, die die SNV-Routen bereitstellen soll:

```json
{
  "function_modules": [
    [{ "key": "LoadSnvData" }, "VariantFilter"],
    [{ "key": "GetSnvCache" }, "VariantFilter"]
  ]
}
```

Zusätzlich muss `MolgenDB` gestaged und konfiguriert sein, da `MolgenSnvSource` davon abhängt.

## Build und Tests

```bash
cargo build -p VariantFilter
cargo build -p VariantFilter --release
cargo test -p VariantFilter
```

Das Crate enthält Tests für:

- Protocol-Erzeugung und unbekannte Funktionen;
- Lifecycle und Klonen von Operationen;
- atomare Veröffentlichung und Abbruchverhalten;
- veraltete parallele Loads;
- Session-Isolation und Ownership;
- Cache-Cleanup;
- Validierung des SNV-Rohmodells und der Beziehungen;
- Erhalt von Annotationen, Variant-Maps und Serialisierungsgröße;
- Laden der dynamischen Bibliothek.

Python-Helfer unter `python/` unterstützen Fixture-Upload und Coverage-Adapter; sie ersetzen die Rust-Tests nicht.

## Bekannte Einschränkungen und Quellinkonsistenzen

- Die Login-Routen in `UserApi` greifen auf `authorized.user.session_key` zu, aber die hochgeladene Struktur `AuthenticateToken` definiert kein Feld `session_key`. Der Login-Build muss vor dem Kompilieren und vor einer sessionbezogenen Nutzung des Caches bereinigt werden.
- `VariantFilter` fehlt in den eingecheckten Default-/Deployment-Mappings, obwohl Routen und Crate vorhanden sind.
- Die aktuelle Analyseauswahl ist temporär und sollte durch einen expliziten UI-/API-Vertrag ersetzt werden.
- Der Cache kann sensible genetische Daten im Prozessspeicher enthalten; der Diagnoseendpunkt liefert das vollständige validierte Rohdataset. Erforderlich sind strikte Autorisierung, Speichergrenzen, Retention-Regeln und zurückhaltendes Logging.
- Cache-Cleanup ist Best Effort und überlebt keinen Prozessabsturz.
- `Send` und `Sync` werden manuell mit `unsafe` implementiert.
- Die in der Haupt-README beschriebenen Grenzen von Rust-Plugin-ABI und Library-Handle-Lebensdauer gelten weiterhin.

## Quellstruktur

```text
Plugins/VariantFilter/
├── Cargo.toml
├── python/
├── src/
│   ├── Application/          # Laden, Source-Adapter, Session-Cache
│   ├── Domain/               # autoritatives SNV-Modell und Variant-Map
│   ├── Functions/            # Protocol-Factory
│   ├── Operations/           # LoadSnvData und GetSnvCache
│   └── lib.rs
└── tests/
```

## Weiterführende Dokumentation

- [EZF-Backend-REST-API](../../README_DE.md#rest-api)
- [EZF-Backend-Plugin-System](../../README_DE.md#plugin-system)
- [MolgenDB-Plugin](../Database/MolgenDB/README_DE.md)
