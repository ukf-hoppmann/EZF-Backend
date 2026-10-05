# VariantFilter-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md) · [Datenbank-Plugin-Architektur](../../docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)

`VariantFilter` verantwortet sessionbezogenes SNV-Loading, Cache-Lesen und Variant-Filtering. Das Plugin liefert framework-neutrale Endpoint-Metadaten; HTTP, Authentifizierung, CORS und Session-Cookies bleiben in `UserApi`.

## Status

| Eigenschaft | Aktueller Wert |
| --- | --- |
| Paket | `VariantFilter` |
| Paketversion | `0.9.8` |
| Plugin-Typ | `Domain` |
| Bibliothekstyp | Rust `cdylib` |
| Laufzeitname | `VariantFilter` |
| Logischer Vertrag | `7` |
| Stabile ABI | V2 / `InstantiateV2` |

## Endpunkte

| Methode | Pfad | Zweck |
| --- | --- | --- |
| POST | `/loadSnvData` | SNV-Daten für eindeutige Patienten-UUIDs in den Session-Cache laden |
| GET | `/getSnvCache` | SNV-Daten des authentifizierten Session-Scopes liefern |
| POST | `/filterSnvData` | typisiertes `FilterSettings` gegen den aktuellen Session-Cache auswerten |

### Request-Verhalten

`/loadSnvData` akzeptiert JSON mit `patient_ids`. Leere und doppelte Patienten-IDs werden abgewiesen.

`/filterSnvData` verwendet den Filtervertrag aus `src/Entities/SnvFilter.rs`. Aktive Filter werden mit `AND` kombiniert. Simple Filters arbeiten auf den indizierten Varianten; optionale Parent-IDs wählen die unterstützten MOI-Auswertungsmodi.

Ein Cache-Miss wird als `404` gemeldet. Das rohe Browser-Session-Cookie wird weder an das Plugin weitergegeben noch in Responses offengelegt.

Die aktuelle Implementierung liefert für Filterfamilien, deren Quelldaten noch nicht geladen sind, eine beschreibende `400`-Antwort, darunter CNV- und gnomAD-basierte Filter.

## Datenfluss

```mermaid
flowchart LR
    Client --> UserApi
    UserApi -->|bereinigter Principal + opake Session-ID| VF[VariantFilter]
    VF --> Load[Application Load Service]
    Load --> Cache[(SNV Session-Cache)]
    Load --> Adapter[Molgen-Adapter]
    Adapter --> Contracts[DatabaseContracts]
    Contracts --> Host[PluginHost]
    Host --> MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
    VF --> Filtered[(Filterergebnis-Cache)]
```

## Datenbankgrenze

`src/Adapters/Reading/Molgen.rs` besitzt das SNV-SQL und wandelt die Patienten-IDs in einen neutralen `DatabaseContracts`-Request um. Als Result-Spalte wird ausschließlich das erwartete `payload`-Feld angefordert; die Ausführung erfolgt über `IPlugin::execute_database`.

MolgenDB sieht nur die neutralen Datenbankverträge und kennt weder VariantFilter-Domain-DTOs noch Filterlogik.

`Application::load` besitzt Validierung, Load-Tickets, Payload-Normalisierung, Domain-Validierung, Generation Ordering und atomare Veröffentlichung. Fehlgeschlagene Loads ersetzen den letzten erfolgreichen Cache-Eintrag nicht.

## Session-Grenze

`UserApi` leitet aus dem Browser-`sid_token` eine opake Session-ID ab und setzt nur diesen Wert in `PluginPrincipal.session_id`.

`VariantFilter` verwendet diese ID als Cache-Schlüssel und prüft beim Zugriff auf Filterergebnisse den zugehörigen authentifizierten Benutzer.

Beim Schließen einer Backend-Session führt `VariantFilter::on_session_closed()` das Cleanup für genau diese opake Session-ID aus.

Das Plugin erhält niemals:

- das rohe Session-Cookie
- Keycloak Access-/Refresh-Tokens
- Identity-Provider-Tokens
- Keycloak Client-Secrets

## Begrenzte In-Memory-Caches

### SNV-Cache

| Limit | Standard |
| --- | ---: |
| Idle-TTL | `30 min` |
| Maximale Sessions | `16` |
| geschätzter Resident-Memory | `256 MiB` |

Umgebung:

```text
VARIANT_FILTER_SNV_CACHE_TTL_SECS
VARIANT_FILTER_SNV_CACHE_MAX_SESSIONS
VARIANT_FILTER_SNV_CACHE_MAX_BYTES
```

### Filterergebnis-Cache

| Limit | Standard |
| --- | ---: |
| Idle-TTL | `10 min` |
| Maximale Sessions | `16` |
| geschätzter Resident-Memory | `128 MiB` |

Umgebung:

```text
VARIANT_FILTER_FILTERED_CACHE_TTL_SECS
VARIANT_FILTER_FILTERED_CACHE_MAX_SESSIONS
VARIANT_FILTER_FILTERED_CACHE_MAX_BYTES
```

Beide Caches besitzen Begrenzungen für Session-Anzahl und Memory-Budget. Die Eviction erfolgt LRU-basiert unter geeigneten inaktiven Sessions; aktive SNV-Loads werden nicht verdrängt.

## Lifecycle

`VariantFilter` hält nur leichtgewichtigen Runtime-Zustand und die vom Host übergebene Datenbank-Capability. Beim Unload gibt es die Capability frei und markiert sich als unloaded.

`PluginHost` stellt sicher, dass zugelassene Calls vor `on_unload` gequiesced sind und die Bibliothek erst nach einem sicheren Lifecycle-Ende freigegeben wird.

## Tests

Die VariantFilter-Tests decken ab:

- Endpoint-/Manifest-Migration weg vom alten Protocol-Operation
- Session-Ownership und Cleanup
- SNV-Auswahl und Normalisierung
- ungültige/missgebildete SNV-Relations und Hashes
- TTL-, Session- und Memory-Limits des Caches
- Reihenfolge paralleler Load-Publikationen
- Cache für Filterergebnisse

Sinnvolle Befehle:

```bash
cargo test -p VariantFilter
cargo test -p VariantFilter --test process_tracker_redesign
cargo test -p VariantFilter --test snv_cache
cargo test -p VariantFilter --test snv_load
cargo test -p VariantFilter --test snv_raw_data
```

## Quellstruktur

```text
Plugins/VariantFilter/
├── Cargo.toml
├── README.md
├── README_DE.md
├── sql/snv_loaded.sql
├── python/                  # Test-/Integrationshilfen
└── src/
    ├── Api/
    ├── Adapters/Reading/
    ├── Application/
    ├── Domain/
    ├── Entities/
    ├── Support/
    └── lib.rs
```
