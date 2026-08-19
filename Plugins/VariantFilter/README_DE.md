# VariantFilter-Plugin

[English documentation](README.md) · [Hauptdokumentation](../../README_DE.md)

`VariantFilter` besitzt das sessionbezogene Laden von SNV-Daten und den Cache-Abruf. Endpunkt- und Funktionsmanifest werden aus `src/Api/mod.rs` exportiert; HTTP- und Login-Aufgaben bleiben in `UserApi`.

## Datenfluss

```mermaid
flowchart LR
    Client --> UserApi
    UserApi -->|bereinigter Principal + undurchsichtiger Session-Digest| VF[VariantFilter]
    VF --> Cache[(sessionbezogener SNV-Cache)]
    VF --> MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
```

## Endpunkte

| Methode | Pfad | Vertrag |
|---|---|---|
| POST | `/loadSnvData` | JSON `{ "patient_ids": [UUID, ...] }`, maximal 2 MiB; das Manifest veröffentlicht ein Swagger-Request-Beispiel |
| GET | `/getSnvCache` | liefert den Cache der authentifizierten Session |

Leere und doppelte Patienten-ID-Listen werden abgelehnt. Ein Cache-Miss liefert `404`, ohne den rohen Session-Cookie offenzulegen.

## Funktionen

- `LoadSnvData`
- `GetSnvCache`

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
