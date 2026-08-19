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
| POST | `/loadSnvData` | JSON `{ "patient_ids": [UUID, ...] }`, maximum 2 MiB; the manifest publishes a Swagger request example |
| GET | `/getSnvCache` | returns the cache for the authenticated session |

The plugin rejects empty and duplicate patient-ID lists. A cache miss returns `404` without exposing the raw session cookie.

## Functions

- `LoadSnvData`
- `GetSnvCache`

## Session boundary

`UserApi` hashes the `sid_token` value and exposes only the resulting opaque identifier through `PluginPrincipal.session_id`. The same identifier is sent to loaded plugins through `PluginSessionContext` when a backend session is removed or expires. The plugin never receives the cookie, JWTs, or Keycloak secrets.

`VariantFilter` implements `IPlugin::on_session_closed()` and clears its own entry from `shared_snv_cache()`. There is no VariantFilter-specific cache adapter in `UserApi`; the static session layer broadcasts a generic lifecycle event through `Factory::notify_session_closed()`. Cleanup errors are logged without preventing logout or expired-session removal.

## Lifecycle

`CreatePlugin()` is side-effect-free; `on_load()` initializes runtime configuration. Endpoint work runs on request-scoped plugin instances, while session cleanup is handled by the loaded plugin instance through `on_session_closed()`. The contract version is `5` and the constructor symbol is `InstantiateV5`. Host and all plugins must be rebuilt together after any ABI-relevant contract change.

## Build and tests

```bash
cargo build -p VariantFilter
cargo test -p VariantFilter
```

The plugin and host must be rebuilt together after shared contract changes.
