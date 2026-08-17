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
| POST | `/loadSnvData` | JSON `{ "patient_ids": [UUID, ...] }`, maximal 2 MiB |
| GET | `/getSnvCache` | liefert den Cache der authentifizierten Session |

Leere und doppelte Patienten-ID-Listen werden abgelehnt. Ein Cache-Miss liefert `404`, ohne den rohen Session-Cookie offenzulegen.

## Funktionen

- `LoadSnvData`
- `GetSnvCache`

## Session-Grenze

`UserApi` hasht den Wert von `sid_token` und übergibt nur den daraus entstandenen undurchsichtigen Bezeichner über `PluginPrincipal.session_id`. Das Plugin erhält weder Cookie noch JWTs oder Keycloak-Secrets. Die Logout-Bereinigung läuft weiterhin über den Kompatibilitätsadapter `UserApi::ApiCallsForVariantFilter`.

## Lebenszyklus

`CreatePlugin()` ist nebenwirkungsfrei; `on_load()` initialisiert die Laufzeitkonfiguration. Endpunktarbeit läuft auf requestbezogenen Plugininstanzen. Das Konstruktorsymbol lautet `InstantiateV2`.

## Build und Tests

```bash
cargo build -p VariantFilter
cargo test -p VariantFilter
```

Plugin und Host müssen nach Änderungen an gemeinsamen Vertragstypen gemeinsam neu gebaut werden.
