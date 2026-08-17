# VariantFilter plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../README.md)

`VariantFilter` owns session-related SNV loading and cache retrieval. It exports its endpoint and function manifest from `src/Api/mod.rs`; HTTP and login concerns remain in `UserApi`.

## Data flow

```mermaid
flowchart LR
    Client --> UserApi
    UserApi -->|sanitized principal + opaque session digest| VF[VariantFilter]
    VF --> Cache[(session-related SNV cache)]
    VF --> MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
```

## Endpoints

| Method | Path | Contract |
|---|---|---|
| POST | `/loadSnvData` | JSON `{ "patient_ids": [UUID, ...] }`, maximum 2 MiB |
| GET | `/getSnvCache` | returns the cache for the authenticated session |

The plugin rejects empty and duplicate patient-ID lists. A cache miss returns `404` without exposing the raw session cookie.

## Functions

- `LoadSnvData`
- `GetSnvCache`

## Session boundary

`UserApi` hashes the `sid_token` value and exposes only the resulting opaque identifier through `PluginPrincipal.session_id`. The plugin never receives the cookie, JWTs or Keycloak secrets. Logout cleanup continues through the compatibility adapter in `UserApi::ApiCallsForVariantFilter`.

## Lifecycle

`CreatePlugin()` is side-effect-free; `on_load()` initializes runtime configuration. Endpoint work runs on request-scoped plugin instances. The constructor symbol is `InstantiateV2`.

## Build and tests

```bash
cargo build -p VariantFilter
cargo test -p VariantFilter
```

The plugin and host must be rebuilt together after shared contract changes.
