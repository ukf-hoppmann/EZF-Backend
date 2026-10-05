# VariantFilter plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../README.md) · [Database plugin architecture](../../docs/DATABASE_PLUGIN_ARCHITECTURE.md)

`VariantFilter` owns session-scoped SNV loading, cache retrieval, and variant filtering. It exposes framework-neutral endpoint metadata; HTTP, authentication, CORS, and session-cookie handling remain in `UserApi`.

## Status

| Property | Current value |
| --- | --- |
| Package | `VariantFilter` |
| Package version | `0.9.8` |
| Plugin kind | `Domain` |
| Library type | Rust `cdylib` |
| Runtime name | `VariantFilter` |
| Logical contract | `7` |
| Stable ABI | V2 / `InstantiateV2` |

## Endpoints

| Method | Path | Purpose |
| --- | --- | --- |
| POST | `/loadSnvData` | load SNV data for unique patient UUIDs into the session cache |
| GET | `/getSnvCache` | return the authenticated session's cached SNV dataset |
| POST | `/filterSnvData` | evaluate typed `FilterSettings` against the current session cache |

### Request behavior

`/loadSnvData` accepts JSON with a `patient_ids` array. Empty and duplicate patient-ID lists are rejected.

`/filterSnvData` accepts the typed filter contract from `src/Entities/SnvFilter.rs`. Active filters are combined with `AND`. Simple filters operate on the indexed variants; optional parent identifiers select the supported MOI evaluation modes.

A cache miss is reported as `404`. The raw browser session cookie is never exposed in the response or sent to the plugin.

The current implementation returns a descriptive `400` for filter families whose source data is not loaded yet, including CNV and gnomAD-based filters.

## Data flow

```mermaid
flowchart LR
    Client --> UserApi
    UserApi -->|sanitized principal + opaque session id| VF[VariantFilter]
    VF --> Load[Application load service]
    Load --> Cache[(SNV session cache)]
    Load --> Adapter[Molgen adapter]
    Adapter --> Contracts[DatabaseContracts]
    Contracts --> Host[PluginHost]
    Host --> MDB[MolgenDB]
    MDB --> SQL[(Microsoft SQL Server)]
    VF --> Filtered[(filtered-result cache)]
```

## Database boundary

`src/Adapters/Reading/Molgen.rs` owns the SNV SQL and converts the patient-ID input into a neutral `DatabaseContracts` request. It declares the expected `payload` result column and calls the database capability through `IPlugin::execute_database`.

MolgenDB sees only neutral database contracts. It does not import VariantFilter domain DTOs or filtering logic.

`Application::load` owns validation, load tickets, payload normalization, domain validation, generation ordering, and atomic publication. Failed loads do not replace the previous successful cache entry.

## Session boundary

`UserApi` derives an opaque session identifier from the browser's `sid_token` and places only that value in `PluginPrincipal.session_id`.

`VariantFilter` uses that identifier as the session-cache key and checks the authenticated user when reading filtered results.

When a backend session closes, `VariantFilter::on_session_closed()` clears the cache entry for that opaque session identifier.

The plugin never receives:

- the raw session cookie
- Keycloak access/refresh tokens
- identity-provider tokens
- Keycloak client secrets

## Bounded in-memory caches

### SNV cache

| Limit | Default |
| --- | ---: |
| Idle TTL | `30 min` |
| Maximum sessions | `16` |
| Estimated resident memory | `256 MiB` |

Environment:

```text
VARIANT_FILTER_SNV_CACHE_TTL_SECS
VARIANT_FILTER_SNV_CACHE_MAX_SESSIONS
VARIANT_FILTER_SNV_CACHE_MAX_BYTES
```

### Filtered-result cache

| Limit | Default |
| --- | ---: |
| Idle TTL | `10 min` |
| Maximum sessions | `16` |
| Estimated resident memory | `128 MiB` |

Environment:

```text
VARIANT_FILTER_FILTERED_CACHE_TTL_SECS
VARIANT_FILTER_FILTERED_CACHE_MAX_SESSIONS
VARIANT_FILTER_FILTERED_CACHE_MAX_BYTES
```

Both caches use bounded session counts and memory budgets. Eviction is least-recently-used among eligible inactive sessions, and in-flight SNV loads are protected from eviction.

## Lifecycle

`VariantFilter` stores only lightweight runtime state and the database capability supplied by the host. On unload it releases the capability and marks itself unloaded.

PluginHost guarantees that admitted calls are quiesced before `on_unload` and that the library remains loaded until lifecycle completion is safe.

## Testing

VariantFilter tests cover:

- endpoint/manifest migration away from the old protocol operation
- session ownership and cleanup
- SNV load selection and normalization
- invalid/malformed SNV relationships and hashes
- cache TTL, session limits and memory budget behavior
- concurrent load publication ordering
- filtered-result caching

Useful commands:

```bash
cargo test -p VariantFilter
cargo test -p VariantFilter --test process_tracker_redesign
cargo test -p VariantFilter --test snv_cache
cargo test -p VariantFilter --test snv_load
cargo test -p VariantFilter --test snv_raw_data
```

## Source structure

```text
Plugins/VariantFilter/
├── Cargo.toml
├── README.md
├── README_DE.md
├── sql/snv_loaded.sql
├── python/                  # test/integration helpers
└── src/
    ├── Api/
    ├── Adapters/Reading/
    ├── Application/
    ├── Domain/
    ├── Entities/
    ├── Support/
    └── lib.rs
```
