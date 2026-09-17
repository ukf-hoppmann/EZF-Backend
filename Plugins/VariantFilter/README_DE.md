# VariantFilter-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md)

`VariantFilter` besitzt das sessionbezogene Laden, den Cache-Abruf und die Filterung von SNV-Daten. Das Endpunktmanifest wird aus `src/Api/mod.rs` exportiert; HTTP- und Login-Aufgaben bleiben in `UserApi`.

## Datenfluss

```mermaid
flowchart LR
    Client --> UserApi
    UserApi -->|bereinigter Principal + undurchsichtiger Session-Digest| VF[VariantFilter]
    VF --> Cache[(sessionbezogener SNV-Cache)]
    VF --> Adapter[VariantFilter-Molgen-Adapter]
    Adapter -->|DatabaseContracts| MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
```

## Endpunkte

| Methode | Pfad | Vertrag |
|---|---|---|
| POST | `/loadSnvData` | JSON `{ "patient_ids": [UUID, ...] }`, maximal 2 MiB; das Manifest veröffentlicht ein Swagger-Request-Beispiel |
| GET | `/getSnvCache` | liefert den Cache der authentifizierten Session |
| POST | `/filterSnvData` | typisiertes `FilterSettings`-JSON; wertet Simple-, Complex-/MOI- und Custom-Filter gegen den aktuellen Session-Cache aus |

Leere und doppelte Patienten-ID-Listen werden abgelehnt. Ein Cache-Miss liefert `404`, ohne den rohen Session-Cookie offenzulegen. Die Filterung liefert eine vollständige, referenziell gültige Teilmenge der SNV-Rohdatenform und speichert ein erfolgreiches Ergebnis im kurzlebigen sessionbezogenen Filterergebnis-Cache. Pagination folgt später.

`/filterSnvData` akzeptiert den Vertrag `FilterSettings` aus dem
[`docs/guides/variant-filter-contract.md`](../../docs/guides/variant-filter-contract.md).
JSON-Feldnamen verwenden `snake_case`. Aktive Filter werden mit `AND` verknüpft;
Simple Filter gelten für Index-Varianten, optionale Eltern-IDs wählen Index-only-,
Duo- oder Trio-MOI-Prüfungen. Die Antwort enthält `kept_variant_count` und ein
gefiltertes `raw_data`-Objekt. CNV- und gnomAD-Filter liefern derzeit eine
verständliche `400`-Antwort, weil die Quelldaten noch nicht geladen werden.

Die Endpunkte rufen pluginlokale Application Services direkt auf. Der VariantFilter veröffentlicht
keine globalen Protokollfunktionen und erweitert `KindOfUserFunction` nicht.

## Session-Grenze

`UserApi` hasht den Wert von `sid_token` und übergibt nur den daraus entstandenen undurchsichtigen Bezeichner über `PluginPrincipal.session_id`. Derselbe Identifier wird über `PluginSessionContext` an geladene Plugins gesendet, wenn eine Backend-Session entfernt wird oder abläuft. Das Plugin erhält weder Cookie noch JWTs oder Keycloak-Secrets.

`VariantFilter` implementiert `IPlugin::on_session_closed()` und entfernt seinen eigenen Eintrag aus `shared_snv_cache()`. In `UserApi` existiert kein VariantFilter-spezifischer Cache-Adapter mehr; die statische Session-Schicht verteilt stattdessen ein generisches Lebenszyklusereignis über `Factory::notify_session_closed()`. Fehler der Bereinigung werden protokolliert, ohne Logout oder das Entfernen abgelaufener Sessions zu verhindern.

## Lebenszyklus

`CreatePlugin()` ist nebenwirkungsfrei; `on_load()` initialisiert die Laufzeitkonfiguration. Endpunktarbeit läuft auf requestbezogenen Plugininstanzen, während die Session-Bereinigung durch die geladene Plugininstanz über `on_session_closed()` erfolgt. Die Vertragsversion ist `5` und das Konstruktorsymbol lautet `InstantiateV5`. Host und alle Plugins müssen nach jeder ABI-relevanten Vertragsänderung gemeinsam neu gebaut werden.

## Build und Tests

```bash
cargo build -p VariantFilter
cargo test -p VariantFilter
```

Plugin und Host müssen nach Änderungen an gemeinsamen Vertragstypen gemeinsam neu gebaut werden.
