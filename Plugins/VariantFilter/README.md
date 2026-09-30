# VariantFilter plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../README.md)

`VariantFilter` owns session-related SNV loading, cache retrieval, and filtering. It exports its endpoint manifest from `src/Api/mod.rs`; HTTP and login concerns remain in `UserApi`.

## Data flow

```mermaid
flowchart LR
    Client --> UserApi
    UserApi -->|sanitized principal + opaque session digest| VF[VariantFilter]
    VF --> Cache[(session-related SNV cache)]
    VF --> Load[SNV load application service]
    Load --> Adapter[VariantFilter Molgen adapter]
    Adapter -->|QueryRequest / ResultSet| MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
```

## Endpoints

| Method | Path | Contract |
|---|---|---|
| POST | `/loadSnvData` | JSON `{ "patient_ids": [UUID, ...] }`, maximum 2 MiB; the manifest publishes a Swagger request example |
| GET | `/getSnvCache` | returns the cache for the authenticated session |
| POST | `/filterSnvData` | typed `FilterSettings` JSON; evaluates simple, complex/MOI, and custom filters against the current session cache |

The plugin rejects empty and duplicate patient-ID lists. A cache miss returns `404` without exposing the raw session cookie. Filtering returns a complete, referentially valid subset of the cached SNV raw-data shape and stores the successful result in the short-lived session-scoped filtered-result cache. Pagination is a later follow-up.

`/filterSnvData` accepts the `FilterSettings` contract defined in
[`src/Entities/SnvFilter.rs`](src/Entities/SnvFilter.rs).
JSON field names use `snake_case`. Active filters are combined with `AND`; simple
filters apply to index variants, while optional parent IDs select index-only,
Duo, or Trio MOI evaluation. The response contains `kept_variant_count` and a
filtered `raw_data` object. CNV and gnomAD filters currently return a readable
`400` response because their source data is not loaded yet.

The endpoints invoke plugin-local application services directly. VariantFilter does not publish
global protocol functions and does not add variants to `KindOfUserFunction`.

## Database boundary

The Molgen adapter in `src/Adapters/Molgen.rs` owns `sql/snv_loaded.sql`. It serializes the patient
IDs into one bound parameter, declares only the expected `payload: Text` result column, and invokes
`MolgenDB` through `IPlugin::execute_database`. MolgenDB sees only neutral `DatabaseContracts`; it
does not import VariantFilter DTOs or interpret the SNV payload.

`Application::load::load_snvs_with` owns request validation, cache tickets, payload normalization,
domain validation, and publication. Source, normalization, and validation failures abort the
in-progress load. If an analysis is missing, the response is `NotLoaded` and the previous cache
entry remains unchanged.

The active path uses neither `KindOfUserFunction`, `KindOfRepoType`, `ResultDataRepository`, nor an
`Any` downcast. The former VariantFilter Protocol implementation has been removed; the module now
contains only the endpoint-local application and adapter path.

See [Domain-neutral database plugin architecture](../../docs/DATABASE_PLUGIN_ARCHITECTURE.md) for
the shared contracts, module ownership, migration state, and extension rules.

## Session boundary

`UserApi` hashes the `sid_token` value and exposes only the resulting opaque identifier through `PluginPrincipal.session_id`. The same identifier is sent to loaded plugins through `PluginSessionContext` when a backend session is removed or expires. The plugin never receives the cookie, JWTs, or Keycloak secrets.

`VariantFilter` implements `IPlugin::on_session_closed()` and clears its own entry from `shared_snv_cache()`. There is no VariantFilter-specific cache adapter in `UserApi`; the static session layer broadcasts a generic lifecycle event through `Factory::notify_session_closed()`. Cleanup errors are logged without preventing logout or expired-session removal.

## Lifecycle

`CreatePlugin()` is side-effect-free; `on_load()` initializes runtime configuration. Endpoint work runs on request-scoped plugin instances, while session cleanup is handled by the loaded plugin instance through `on_session_closed()`. The contract version is `6` and the ABI-v1 constructor symbol is `InstantiateV1`. The dynamic-library boundary itself is C-compatible: it passes opaque handles and serialized byte buffers, with explicit producer-side deallocation and panic containment. Host and all plugins must be rebuilt together after any ABI-relevant contract change.

## Build and tests

```bash
cargo build -p VariantFilter
cargo test -p VariantFilter
```

The plugin and host must be rebuilt together after shared contract changes.
