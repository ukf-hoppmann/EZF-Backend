# VariantFilter-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md)

`VariantFilter` besitzt das sessionbezogene Laden, den Cache-Abruf und die Filterung von SNV-Daten. Das Endpunktmanifest wird aus `src/Api/mod.rs` exportiert; HTTP- und Login-Aufgaben bleiben in `UserApi`.

## Datenfluss

```mermaid
flowchart LR
    Client --> UserApi
    UserApi -->|bereinigter Principal + undurchsichtiger Session-Digest| VF[VariantFilter]
    VF --> Cache[(sessionbezogener SNV-Cache)]
    VF --> Load[SNV-Load-Application-Service]
    Load --> Adapter[VariantFilter-Molgen-Adapter]
    Adapter -->|QueryRequest / ResultSet| MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
```

## Endpunkte

| Methode | Pfad | Vertrag |
|---|---|---|
| POST | `/loadSnvData` | JSON `{ "patient_ids": [UUID, ...] }`, maximal 2 MiB; das Manifest veröffentlicht ein Swagger-Request-Beispiel |
| GET | `/getSnvCache` | liefert den Cache der authentifizierten Session |
| POST | `/filterSnvData` | typisiertes `FilterSettings`-JSON; wertet Simple-, Complex-/MOI- und Custom-Filter gegen den aktuellen Session-Cache aus |

Leere und doppelte Patienten-ID-Listen werden abgelehnt. Ein Cache-Miss liefert `404`, ohne den rohen Session-Cookie offenzulegen. Die Filterung liefert eine vollständige, referenziell gültige Teilmenge der SNV-Rohdatenform und speichert ein erfolgreiches Ergebnis im kurzlebigen sessionbezogenen Filterergebnis-Cache. Pagination folgt später.

`/filterSnvData` akzeptiert den in
[`src/Entities/SnvFilter.rs`](src/Entities/SnvFilter.rs) definierten Vertrag `FilterSettings`.
JSON-Feldnamen verwenden `snake_case`. Aktive Filter werden mit `AND` verknüpft;
Simple Filter gelten für Index-Varianten, optionale Eltern-IDs wählen Index-only-,
Duo- oder Trio-MOI-Prüfungen. Die Antwort enthält `kept_variant_count` und ein
gefiltertes `raw_data`-Objekt. CNV- und gnomAD-Filter liefern derzeit eine
verständliche `400`-Antwort, weil die Quelldaten noch nicht geladen werden.

Die Endpunkte rufen pluginlokale Application Services direkt auf. Der VariantFilter veröffentlicht
keine globalen Protokollfunktionen und erweitert `KindOfUserFunction` nicht.

## Datenbankgrenze

Der Molgen-Adapter in `src/Adapters/Molgen.rs` besitzt `sql/snv_loaded.sql`. Er serialisiert die
Patienten-IDs in einen gebundenen Parameter, deklariert ausschließlich die erwartete Ergebnisspalte
`payload: Text` und ruft MolgenDB über `IPlugin::execute_database` auf. MolgenDB sieht nur neutrale
`DatabaseContracts`; es importiert keine VariantFilter-DTOs und interpretiert die SNV-Payload nicht.

`Application::load::load_snvs_with` besitzt Request-Validierung, Cache-Tickets,
Payload-Normalisierung, Domain-Validierung und Publish. Source-, Normalisierungs- und
Validierungsfehler brechen den laufenden Load ab. Fehlt eine Analyse, lautet die Antwort
`NotLoaded` und der vorherige Cache-Eintrag bleibt unverändert.

Der aktive Pfad verwendet weder `KindOfUserFunction`, `KindOfRepoType`, `ResultDataRepository` noch
einen `Any`-Downcast. Die frühere VariantFilter-Protocol-Implementierung wurde entfernt; das Modul
enthält nur noch den endpoint-lokalen Application- und Adapterpfad.

Die [domänenneutrale Datenbank-Plugin-Architektur](../../docs/DATABASE_PLUGIN_ARCHITECTURE_DE.md)
dokumentiert gemeinsame Contracts, Modulzuständigkeiten, Migrationsstand und Erweiterungsregeln.

## Session-Grenze

`UserApi` hasht den Wert von `sid_token` und übergibt nur den daraus entstandenen undurchsichtigen Bezeichner über `PluginPrincipal.session_id`. Derselbe Identifier wird über `PluginSessionContext` an geladene Plugins gesendet, wenn eine Backend-Session entfernt wird oder abläuft. Das Plugin erhält weder Cookie noch JWTs oder Keycloak-Secrets.

`VariantFilter` implementiert `IPlugin::on_session_closed()` und entfernt seinen eigenen Eintrag aus `shared_snv_cache()`. In `UserApi` existiert kein VariantFilter-spezifischer Cache-Adapter mehr; die statische Session-Schicht verteilt stattdessen ein generisches Lebenszyklusereignis über `Factory::notify_session_closed()`. Fehler der Bereinigung werden protokolliert, ohne Logout oder das Entfernen abgelaufener Sessions zu verhindern.

## Lebenszyklus

`CreatePlugin()` ist nebenwirkungsfrei; `on_load()` initialisiert die Laufzeitkonfiguration. Endpunktarbeit läuft auf requestbezogenen Plugininstanzen, während die Session-Bereinigung durch die geladene Plugininstanz über `on_session_closed()` erfolgt. Die Vertragsversion ist `6` und das ABI-v1-Konstruktorsymbol lautet `InstantiateV1`. Host und alle Plugins müssen nach jeder ABI-relevanten Vertragsänderung gemeinsam neu gebaut werden.

## Build und Tests

```bash
cargo build -p VariantFilter
cargo test -p VariantFilter
```

Plugin und Host müssen nach Änderungen an gemeinsamen Vertragstypen gemeinsam neu gebaut werden.

## Begrenzte In-Memory-Caches

Die sessionbezogenen Caches sind produktionsseitig begrenzt. Beide verwenden einen **Idle-TTL** (Zugriff oder erfolgreicher Schreibvorgang setzt die Uhr zurück), eine maximale Anzahl paralleler Sessions und ein maximales geschätztes Resident-Memory-Budget. Bei Erreichen eines Limits werden die ältesten inaktiven Einträge per LRU entfernt. Aktive SNV-Ladevorgänge werden nicht verdrängt. Ein einzelner Eintrag, der das gesamte Budget überschreitet, wird abgewiesen.

Die Standardwerte im Production-Image sind:

| Cache | Idle-TTL | Max. Sessions | Max. geschätzter Speicher |
|---|---:|---:|---:|
| SNV | 30 min | 16 | 256 MiB |
| Filtered Result | 10 min | 16 | 128 MiB |

Übersteuerung zur Laufzeit erfolgt über Umgebungsvariablen:

- `VARIANT_FILTER_SNV_CACHE_TTL_SECS`
- `VARIANT_FILTER_SNV_CACHE_MAX_SESSIONS`
- `VARIANT_FILTER_SNV_CACHE_MAX_BYTES`
- `VARIANT_FILTER_FILTERED_CACHE_TTL_SECS`
- `VARIANT_FILTER_FILTERED_CACHE_MAX_SESSIONS`
- `VARIANT_FILTER_FILTERED_CACHE_MAX_BYTES`

Die Memory-Policy basiert bewusst auf einer konservativen Schätzung aus der serialisierten Nutzlast mit einem zweifachen Sicherheitsfaktor plus Verwaltungs-Overhead; sie ist kein Ersatz für die Messung des Container-RSS.
