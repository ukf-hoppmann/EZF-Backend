# VariantFilter-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md) · [REST-API-Architektur](../../docs/REST_API_ARCHITECTURE_DE.md)

`VariantFilter` ist das Domain-Plugin des EZF-Backends zum Laden, Validieren, Cachen und Filtern von Single-Nucleotide-Variant-Daten (SNV). Das Plugin besitzt sein dynamisches REST-Endpunktmanifest und seine Fachlogik. `UserApi` bleibt die zentrale HTTP- und Sicherheitsgrenze und verantwortet Rocket-Startup, Login, Sessions, Keycloak-/LDAP-Integration, Autorisierung, CORS und das zusammengeführte OpenAPI-Dokument.

## Aktuelle Paketmetadaten

| Eigenschaft                 | Wert                                                |
| --------------------------- | --------------------------------------------------- |
| Paket                       | `VariantFilter`                                     |
| Pluginversion               | `0.9.0`                                             |
| Rust-Edition                | `2024`                                              |
| Crate-Typen                 | `rlib`, `cdylib`                                    |
| Pluginart                   | `Domain`                                            |
| Dynamischer Pluginvertrag   | Version `5` / Konstruktor `InstantiateV5`           |
| Primäre Datenquelle         | `MolgenDB` über `UseCases::apply_patient_manager()` |
| Öffentliche REST-Endpunkte  | 3                                                   |
| Registrierte Funktionsnamen | 2                                                   |

Die Plugin-Paketversion wird unabhängig von der Backendversion gepflegt. Einzelheiten stehen unter [Versionierung und Releases](#versionierung-und-releases).

## Verantwortlichkeiten und Grenzen

`VariantFilter` ist verantwortlich für:

- die Veröffentlichung seines Endpunkt- und Funktionsmanifests aus `src/Api/mod.rs`;
- das Laden von SNV-Daten für einen oder mehrere Patienten aus `MolgenDB`;
- die Validierung und Überführung des Rohmodells in ein `SnvDataset`;
- die Trennung von Roh- und Filterdaten nach undurchsichtigem Backend-Sessionbezeichner und Benutzer;
- die Auswertung einfacher, benutzerdefinierter und vererbungsbezogener Filter;
- die Beibehaltung einer referenziell gültigen `SnvRawData`-Struktur in gefilterten Antworten;
- das Löschen plugin-eigener roher Sessiondaten, wenn das Backend eine geschlossene Session meldet.

`VariantFilter` ist **nicht** verantwortlich für:

- Rocket-Startup oder das Mounten von Routen;
- Login, Logout, OIDC, Keycloak, LDAP, ADFS, Cookies oder Token-Refresh;
- UMA-Autorisierung oder Gruppenprüfungen;
- die Veröffentlichung von `/openapi.json` oder der Swagger UI;
- den Empfang roher Session-Cookies, JWTs, Client-Secrets oder LDAP-Zugangsdaten.

Das Plugin erhält ausschließlich den bereinigten `PluginPrincipal`, einschließlich einer von `UserApi` erzeugten undurchsichtigen `session_id`.

## Architektur

```mermaid
flowchart TB
    Client[API-Client / Swagger UI]
    UserApi[UserApi\nRocket + Authentifizierung + Autorisierung]
    Adapter[Dynamischer API-Adapter\nPluginCatalog + Route-Dispatcher]
    Api[VariantFilter-API-Manifest und Handler]

    Load[LoadSnvData-Operation]
    Source[MolgenSnvSource]
    PatientManager[UseCases PatientManager]
    MolgenDB[MolgenDB-Plugin]
    SQL[(Microsoft SQL Server)]

    RawCache[(Sessionbezogener SNV-Cache)]
    Engine[Filter-Engine]
    FilteredCache[(Sessionbezogener Ergebnis-Cache)]

    Client --> UserApi
    UserApi --> Adapter
    Adapter --> Api

    Api -->|POST /loadSnvData| Load
    Load --> Source
    Source --> PatientManager
    PatientManager --> MolgenDB
    MolgenDB --> SQL
    Load --> RawCache

    Api -->|GET /getSnvCache| RawCache
    Api -->|POST /filterSnvData| RawCache
    RawCache --> Engine
    Engine --> FilteredCache
    Engine --> Api
```

### Request-Verarbeitung

```mermaid
sequenceDiagram
    participant Client
    participant UserApi
    participant VF as VariantFilter
    participant Cache as SNV-Cache
    participant Engine as Filter-Engine

    Client->>UserApi: Dynamischer REST-Aufruf
    UserApi->>UserApi: Session und Berechtigung prüfen
    UserApi->>VF: PluginEndpointRequest + bereinigter Principal

    alt POST /loadSnvData
        VF->>VF: Patienten-UUID-Liste validieren
        VF->>VF: Daten über MolgenDB laden und validieren
        VF->>Cache: Neue Generation atomar veröffentlichen
    else POST /filterSnvData
        VF->>Cache: Aktuelle Sessiongeneration lesen
        Cache-->>VF: Validiertes SnvDataset
        VF->>Engine: FilterSettings
        Engine-->>VF: Referenziell gültige Teilmenge
        VF->>VF: Gefilterten Ergebnissnapshot veröffentlichen
    else GET /getSnvCache
        VF->>Cache: Eigentümer-geprüften Cacheeintrag lesen
    end

    VF-->>UserApi: PluginEndpointResponse
    UserApi-->>Client: Validierte HTTP-Antwort
```

## Dynamische REST-API

Der Host mountet die folgenden Pfade unter der konfigurierten `baseUrlExtension`. Das Plugin deklariert die Pfade relativ zu diesem Basispfad.

| Methode | Pfad             | Request                                                                     | Ergebnis                                                                              |
| ------- | ---------------- | --------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| `POST`  | `/loadSnvData`   | JSON-Objekt mit einem nicht leeren, duplikatfreien UUID-Array `patient_ids` | Ladestatus und Metadaten; bei Erfolg Veröffentlichung einer neuen Roh-Cachegeneration |
| `POST`  | `/filterSnvData` | Typisierter JSON-Body `FilterSettings`                                      | Gefilterte `SnvRawData`-Teilmenge und `kept_variant_count`                            |
| `GET`   | `/getSnvCache`   | Kein Queryparameter und kein Request-Body                                   | Aktueller eigentümergeprüfter roher SNV-Cache; `404`, wenn kein Cache existiert       |

Alle Endpunkte unterliegen der in `UserApi` durchgesetzten Authentifizierungs- und Autorisierungsrichtlinie. Das Pluginmanifest liefert Swagger-Summaries und Request-Body-Beispiele für beide POST-Endpunkte.

### `POST /loadSnvData`

Request:

```json
{
  "patient_ids": [
    "00000000-0000-0000-0000-000000000001",
    "00000000-0000-0000-0000-000000000002"
  ]
}
```

Regeln:

- mindestens eine Patienten-UUID ist erforderlich;
- doppelte UUIDs werden abgelehnt;
- der authentifizierte Benutzer wird aus `PluginPrincipal` übernommen und kann nicht vom Client gesetzt werden;
- der undurchsichtige Sessionbezeichner wird aus `PluginPrincipal` übernommen und kann nicht vom Client gesetzt werden;
- die Daten werden über `MolgenSnvSource` und `MolgenDB` geladen;
- die Liste ausgewählter Analysen muss der angeforderten Patientenliste entsprechen;
- eine fehlende Analyse liefert `NotLoaded` und erhält die vorherige Cachegeneration;
- ein erfolgreicher Load validiert das vollständige Rohmodell vor der atomaren Veröffentlichung;
- ein älterer paralleler Load kann eine neuere Veröffentlichung nicht überschreiben.

Die Antwort enthält Ladestatus, Load-ID, Generation, ausgewählte Patienten und Analysen, Variantenanzahl, Annotationsnamen, serialisierten Cache-Footprint, Dauer und Warnungen. Solange die UI keine explizite Analyseauswahl übermittelt, kann die Quelle vorübergehend `analyses[0]` auswählen und eine Warnung zurückgeben.

Beispielaufruf:

```bash
curl --fail-with-body \
  --request POST \
  --header 'Content-Type: application/json' \
  --cookie cookies.txt \
  --data @load-snv-data.json \
  "${BACKEND_URL}/loadSnvData"
```

### `POST /filterSnvData`

Der Endpunkt wertet ein typisiertes `FilterSettings`-Objekt gegen die bereits für die aktuelle Session geladenen rohen SNV-Daten aus. Er verwendet nicht den älteren Funktions-/Protokoll-Dispatcher, sondern ruft die plugin-lokale Filter-Engine direkt auf.

Beispielrequest:

```json
{
  "index_uuid": "00000000-0000-0000-0000-000000000001",
  "simple_filter_parameter": {
    "is_cnv_change_filter": false,
    "min_cnv_gain": null,
    "min_cnv_loss": null,
    "is_panel_filter": true,
    "panel_gene_set": ["BRCA1", "BRCA2"],
    "is_lookup_filter": false,
    "lookup_gene_set": [],
    "is_read_depth_filter": true,
    "min_read_depth": 20,
    "is_gnomad_filter": false,
    "max_frequency": null,
    "is_impact_filter": true,
    "impact_set": ["HIGH", "MED"]
  },
  "complex_filter_parameter": {
    "paternal_uuid": "00000000-0000-0000-0000-000000000002",
    "maternal_uuid": "00000000-0000-0000-0000-000000000003",
    "mode_of_inheritance": "COMP_HET",
    "check_for_denovo": false,
    "paternal_disease_known": false,
    "maternal_disease_known": false,
    "stringent": false,
    "include_cnvs": false
  },
  "custom_filters": [
    {
      "filter_column": "is_hotspot",
      "data_type": "boolean",
      "operator": "equals",
      "values": [true]
    },
    {
      "filter_column": "t_alt_count",
      "data_type": "integer",
      "operator": "greater_or_equal",
      "values": [5]
    }
  ]
}
```

Jeder referenzierte Patient muss bereits im Sessioncache vorhanden sein. Spalten benutzerdefinierter Filter müssen in den geladenen Annotationsnamen vorkommen.

Antwortstruktur:

```json
{
  "kept_variant_count": 2,
  "raw_data": {}
}
```

`raw_data` verwendet dieselbe `SnvRawData`-Struktur wie die ungefilterte Cacheantwort, enthält aber nur die von den überlebenden Variantenvorkommen benötigten Datensätze. Das verkürzte Beispiel lässt diese verschachtelten Datensätze weg.

### `GET /getSnvCache`

Dieser Endpunkt leitet Benutzer und Session aus `PluginPrincipal` ab; es gibt keinen vom Client gelieferten Queryparameter. Der aktuelle Rohcache wird nur zurückgegeben, wenn der authentifizierte Benutzer Eigentümer des Cacheeintrags ist. Ein fehlender Eintrag liefert `404`.

```bash
curl --fail-with-body \
  --cookie cookies.txt \
  "${BACKEND_URL}/getSnvCache"
```

Das Löschen des Caches ist absichtlich weder ein öffentlicher REST-Endpunkt noch eine registrierte Pluginfunktion.

## Filtervertrag

Alle aktiven Filter werden logisch mit **UND** verknüpft. Die Auswertungsreihenfolge ist festgelegt:

1. nicht unterstützte Einstellungen ablehnen und den Request gegen die geladenen Annotationsspalten validieren;
2. einfache und benutzerdefinierte Filter auf die Varianten des Indexpatienten anwenden;
3. den komplexen Vererbungsfilter anwenden, wobei Elternvarianten ausschließlich als Evidenz dienen;
4. den ursprünglichen Rohdatengraphen auf die überlebenden Vorkommen reduzieren und die referenzielle Integrität erhalten;
5. das Ergebnis zurückgeben und einen sessionbezogenen gefilterten Snapshot veröffentlichen.

### Einfache Filter

| Filter          | Aktuelles Verhalten                                                                                            |
| --------------- | -------------------------------------------------------------------------------------------------------------- |
| Panelgene       | Groß-/kleinschreibungsunabhängige Schnittmenge mit `hugo_symbol`                                               |
| Lookup-Gene     | Groß-/kleinschreibungsunabhängige Schnittmenge mit `hugo_symbol`                                               |
| Read Depth      | Aus Tumor-/Normal-Referenz- und Alternativzählungen abgeleitet; verwendet wird die kleinere vollständige Tiefe |
| Impact          | Aus `sequence_ontology` abgeleitet; die höchste bekannte Schwere gewinnt                                       |
| gnomAD-Frequenz | Im DTO deklariert, bei Aktivierung derzeit abgelehnt, da keine unterstützte Frequenzspalte geladen wird        |
| CNV-Änderung    | Im DTO deklariert, bei Aktivierung derzeit abgelehnt, da keine CNV-Daten geladen werden                        |

Fehlende Read-Depth-Evidenz entfernt eine Variante nicht. Fehlende oder unbekannte Impact-Evidenz entfernt eine Variante, wenn der Impact-Filter aktiv ist.

### Benutzerdefinierte Filter

Unterstützte Datentypen:

- `integer`
- `float`
- `string`
- `boolean`

Unterstützte Operatoren:

| Operator           | Wertregeln                                                               |
| ------------------ | ------------------------------------------------------------------------ |
| `equals`           | genau ein Wert                                                           |
| `in`               | mindestens ein Wert                                                      |
| `greater_than`     | ein numerischer Wert                                                     |
| `greater_or_equal` | ein numerischer Wert                                                     |
| `less_than`        | ein numerischer Wert                                                     |
| `less_or_equal`    | ein numerischer Wert                                                     |
| `between`          | genau zwei numerische Werte, untere Grenze nicht größer als obere Grenze |

Boolesche Filter unterstützen nur `equals` und `in`. Stringvergleiche mit `equals` und `in` ignorieren ASCII-Groß-/Kleinschreibung. Ein fehlender Annotationswert erfüllt einen benutzerdefinierten Filter nicht.

### Vererbungsmodus-Filter

| Modus      | Bedingung beim Index                                   | Hinweise                                                      |
| ---------- | ------------------------------------------------------ | ------------------------------------------------------------- |
| `DOM`      | heterozygot                                            | Unterstützt Index-only-, Duo- und Trio-Evidenz                |
| `REC`      | homozygot; LOH wird als homozygot behandelt            | Unterstützt Index-only-, Duo- und Trio-Evidenz                |
| `COMP_HET` | zwei verschiedene heterozygote Varianten im selben Gen | Wertet pro Paar Index-only-, Duo- oder Trio-Elternevidenz aus |

Die Elternauswahl wird aus den optionalen UUIDs abgeleitet:

- kein Elternteil: Index-only;
- ein Elternteil: Duo;
- beide Elternteile: Trio.

Ein fehlendes passendes Vorkommen beim Elternteil wird als Wildtyp interpretiert. Ein Vorkommen mit unbekannter oder nicht lesbarer Zygosität ist unbestimmt und erzeugt niemals einen positiven MOI-Treffer.

`check_for_denovo`, `paternal_disease_known` und `maternal_disease_known` schränken die Familienevidenz weiter ein. `include_cnvs` wird derzeit nicht unterstützt. Die Gen-MOI-Quelle ist noch nicht angebunden; deshalb verwirft `stringent: true` momentan jeden Kandidaten.

## Cache- und Session-Lebenszyklus

### Roher SNV-Cache

`InMemorySnvCache` ist prozesslokal und nach dem undurchsichtigen Sessionbezeichner indiziert. Gespeichert werden:

- Eigentümer-Benutzer-ID;
- Load-ID und monoton steigende erfolgreiche Generation;
- Patienten-IDs;
- validiertes `SnvDataset` und `VariantMap`;
- Erstellungszeitpunkt;
- das aktuell aktive Load-Ticket.

Load-Tickets verhindern, dass veraltete parallele Loads neuere Daten ersetzen. Fehlgeschlagene oder abgebrochene Versuche erhöhen die erfolgreiche Generation nicht und überschreiben den vorherigen veröffentlichten Eintrag nicht.

### Gefilterter Ergebnis-Cache

`InMemoryFilteredResultCache` speichert das letzte erfolgreiche Filterergebnis pro Session und Benutzer. Jeder Eintrag enthält:

- die für die Auswertung verwendete Roh-Cachegeneration;
- einen deterministisch serialisierten `FilterSettings`-Fingerprint;
- die gefilterte `SnvRawData`-Teilmenge;
- die Anzahl erhaltener Varianten;
- den Erstellungszeitpunkt.

Der Cache ist derzeit intern und bereitet spätere Konsumenten wie eine Pagination vor. Es gibt keinen öffentlichen Endpunkt zum separaten Abruf.

### Schließen einer Session

Wenn eine Backend-Session entfernt wird oder abläuft, verteilt `UserApi` einen `PluginSessionContext` über den generischen Plugin-Lebenszyklus. `VariantFilter::on_session_closed()` löscht den rohen SNV-Cacheeintrag für diese undurchsichtige Session-ID. Fehler der Bereinigung blockieren weder Logout noch das Entfernen abgelaufener Sessions.

Aktuelle Einschränkung: `on_session_closed()` leert `shared_snv_cache()`, jedoch noch nicht `shared_filtered_result_cache()`. Bis dies ergänzt wird, bleiben gefilterte Snapshots im Prozessspeicher, bis sie ersetzt werden oder der Prozess endet, obwohl sie über eine gültige geschlossene Session nicht mehr erreichbar sind.

Beide Caches existieren ausschließlich im Arbeitsspeicher. Sie gehen bei einem Prozessneustart verloren und werden nicht zwischen Backend-Replikaten geteilt.

## Pluginmanifest und Funktionsmapping

Das Plugin veröffentlicht drei dynamische Endpunkte, aber nur zwei ältere Funktionsnamen:

```text
REST-Endpunkte:
  GET  /getSnvCache
  POST /loadSnvData
  POST /filterSnvData

Registrierte Funktionen:
  GetSnvCache
  LoadSnvData
```

`LoadSnvData` und `GetSnvCache` verwenden weiterhin den internen `Protocol`-/`IOperation`-Pfad. `/filterSnvData` ist ausschließlich ein REST-Endpunkt und ruft `Application::filter_engine::run_filter()` direkt auf. Für das Filtern ist daher kein zusätzlicher Funktionseintrag in `Entities` oder `UseCases` erforderlich.

Das Plugin besitzt dieses Mapping in seinem Manifest. Es darf nicht wieder über die frühere Backendkonfiguration `function_modules` eingeführt werden.

## Quellstruktur

```text
VariantFilter/
├── Cargo.toml
├── README.md
├── README_DE.md
├── src/
│   ├── Api/                 # Dynamisches Endpunktmanifest und Handler
│   ├── Application/
│   │   ├── cache.rs         # Roher Sessioncache
│   │   ├── filtered_cache.rs
│   │   ├── filter_engine.rs
│   │   ├── filter_settings.rs
│   │   ├── load.rs
│   │   └── source.rs
│   ├── Domain/
│   │   ├── annotation.rs
│   │   ├── derived.rs
│   │   ├── moi.rs
│   │   ├── raw_data.rs
│   │   └── variant_map.rs
│   ├── Entities/
│   │   └── SnvFilter.rs    # REST-DTOs und JsonSchema-Typen
│   ├── Functions/          # Ältere Funktion-zu-Protokoll-Builder
│   ├── Operations/         # Ältere Load-/Cache-Operationen
│   └── lib.rs              # IPlugin-/IDomain-Implementierung und Lebenszyklus
├── tests/
└── python/
```

Die `Domain`-Schicht enthält reine Varianten-, Annotations-, Ableitungs- und MOI-Logik. Validierung von Transport-DTOs und Filterorchestrierung liegen in `Application`, da sie von REST-nahen Strukturen abhängen.

## Build und Tests

Die Befehle werden im Root des Backend-Workspaces ausgeführt:

```bash
cargo fmt -p VariantFilter -- --check
cargo check -p VariantFilter --all-targets
cargo clippy -p VariantFilter --all-targets -- -D warnings
cargo test -p VariantFilter
cargo build -p VariantFilter
cargo build -p VariantFilter --release
```

Das Crate erzeugt ein `rlib` für die Rust-Integration und eine plattformspezifische dynamische Bibliothek für den Pluginloader.

Der aktuelle Quellstand enthält Unit- und Integrationstests für:

- Manifest und Swagger-Request-Beispiele;
- Load-Validierung und atomare Veröffentlichung;
- Sessionisolation, Generationen und Ablehnung veralteter Loads;
- Validierung des Rohmodells und Serialisierungs-Roundtrips;
- Annotationstypisierung und Variantenmaps;
- Validierung der Filtereinstellungen;
- Verhalten einfacher und benutzerdefinierter Filter;
- DOM-, REC- und Compound-Heterozygotie-MOI-Matrizen;
- Eigentümerprüfung und Ersetzung des gefilterten Ergebnis-Caches;
- Plugin-Lebenszyklus und dynamisches Downcasting.

`python/rust_coverage_adapter.py` kapselt `cargo llvm-cov` und erzeugt JUnit-/Cobertura-Nachweise. `python/test_molgen_fixture_upload.py` benötigt den Repository-Fixturebaum unter `docs/TestCases/molgen`; dieser Baum ist im eigenständigen Pluginarchiv nicht enthalten.

## Versionierung und Releases

Die Pluginversion wird explizit von den Plugin-Autoren gepflegt:

```toml
[package]
name = "VariantFilter"
version = "0.9.0"
```

Das Versionsskript des Backends muss sämtliche Manifeste unterhalb von `Plugins/` von der automatischen Paketversionsanpassung ausschließen. Für dieses Plugin darf kein `version.workspace = true` verwendet werden, da die effektive Pluginversion sonst unbemerkt an die Backend-Workspaceversion gekoppelt wäre.

Paketversion und Plugin-ABI-Version sind unterschiedliche Konzepte:

- **Paketversion** (`0.9.0`): wird für ein VariantFilter-Release explizit von den Plugin-Autoren geändert;
- **Pluginvertragsversion** (`5` / `InstantiateV5`): wird nur bei Änderungen der gemeinsamen Host-/Plugin-ABI geändert.

Ändert sich ausschließlich das Verhalten des VariantFilters, wird die Paketversion gemäß der Projekt-Releasekonvention angepasst. Ändert sich ein ABI-relevanter gemeinsamer Typ oder eine `IPlugin`-Methode, müssen gemeinsamer Vertrag und Konstruktorsymbol angepasst sowie Host und sämtliche dynamischen Plugins gemeinsam neu gebaut werden.

Empfohlene Release-Checkliste:

1. `Plugins/VariantFilter/Cargo.toml` explizit aktualisieren;
2. beide README-Dateien und relevante API-Vertragsdokumente aktualisieren;
3. Formatierung, Checks, Clippy und Tests ausführen;
4. die dynamische Bibliothek mit derselben Toolchain und denselben gemeinsamen Abhängigkeiten wie der Host bauen;
5. veraltete Pluginbibliotheken mit älteren Konstruktorsymbolen aus dem Deploymentverzeichnis entfernen;
6. prüfen, dass das zusammengeführte `/openapi.json` alle drei VariantFilter-Endpunkte enthält.

## Bekannte Implementierungshinweise

- `load_snv_data_request_example()` serialisiert derzeit `LoadRequest::default()` und erzeugt dadurch ein leeres `patient_ids`-Array. Die Laufzeitvalidierung lehnt eine leere Liste ab, und der Inline-Test erwartet zwei IDs. Die Funktion sollte explizite Beispiel-UUIDs liefern, damit Swagger einen ausführbaren Request anzeigt.
- `filter_snv_data_request_example()` serialisiert `FilterSettings::default()`. Das bildet die Struktur korrekt ab, die Null-`index_uuid` ist aber nur ein Schema-Beispiel und muss durch eine Patienten-UUID aus dem aktuellen Sessioncache ersetzt werden.
- `stringent: true` verwirft alle Kandidaten, bis eine validierte Gen-MOI-Quelle angebunden ist.
- gnomAD- und CNV-Filterfelder sind Bestandteil des Vertrags, aber noch nicht ausführbar.
- der gefilterte Ergebnis-Cache wird derzeit nicht durch `on_session_closed()` geleert.
- das Plugin verwendet prozesslokale In-Memory-Caches und benötigt deshalb bei mehreren Replikaten Sticky Sessions oder eine andere gemeinsame Zustandslösung.

## Sicherheit und Datenverarbeitung

SNV- und Patientendaten sind sensibel. Deployments sollten sicherstellen, dass:

- Pluginbibliotheken und Laufzeitkonfigurationen nur von vertrauenswürdigen Betreibern schreibbar sind;
- Backendprozess und Arbeitsspeicher vor unberechtigten Benutzern geschützt sind;
- HTTPS an der Deploymentgrenze erzwungen wird;
- Logs keine rohen SNV-Payloads, Sessionbezeichner, Cookies oder Tokens enthalten;
- Autorisierungsrichtlinien jeden dynamischen Endpunkt abdecken;
- alte Pluginbinärdateien mit inkompatiblen Konstruktorsymbolen vor dem Startup entfernt werden.

Das Plugin erhält niemals ein Passwort, JWT, Keycloak-Client-Secret, LDAP-Zugangsdaten oder einen rohen Session-Cookie.

## Weiterführende Dokumentation

- [Backend-Hauptdokumentation](../../README_DE.md)
- [Architektur der statischen und dynamischen REST-API](../../docs/REST_API_ARCHITECTURE_DE.md)
- [MolgenDB-Plugin](../Database/MolgenDB/README_DE.md)
- [Englische VariantFilter-Dokumentation](README.md)

## Lizenz

Das Crate deklariert `MIT OR Apache-2.0` in `Cargo.toml`.
