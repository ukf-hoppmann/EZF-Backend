# VariantFilter plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../README.md)

`VariantFilter` implements the session-scoped SNV-loading and cache domain. It accepts patient UUIDs from the REST adapter, reads raw genetic data through `MolgenDB`, validates and normalizes the model, derives a variant map, and publishes one in-memory cache generation per backend session.

## Status

| Property                           | Value                                  |
| ---------------------------------- | -------------------------------------- |
| Cargo package                      | `VariantFilter`                        |
| Package version                    | `3.0.16`                               |
| Plugin kind                        | domain plugin with an in-process cache |
| Library types                      | Rust `rlib` and `cdylib`               |
| Runtime name                       | `VariantFilter`                        |
| Supported configured functions     | `LoadSnvData`, `GetSnvCache`           |
| Plugin-specific configuration file | none                                   |

The package version currently lags behind the workspace version. Align it before the next coordinated release.

`VariantFilter` is mapped in `Config/config_dev.json`, `Config/config_prod.json`, and `Config/config_test.json`. It is not mapped in `Config/config.json`, `Config/config_dev_swagger.json`, or the checked-in `deployment/config.json`; those configurations cannot execute the REST operations without adding both mappings.

## Architecture

```mermaid
flowchart LR
    API[UserApi SNV routes]
    Adapter[ApiCallsForVariantFilter]
    VF[VariantFilter request-scoped clone]
    Load[LoadSnvData operation]
    Source[MolgenSnvSource]
    MDB[MolgenDB plugin]
    DB[(Microsoft SQL Server)]
    Model[Validated SnvDataset]
    Cache[(InMemorySnvCache\nper session)]
    Read[GetSnvCache operation]

    API --> Adapter
    Adapter --> VF
    VF --> Load
    Load --> Source
    Source --> MDB
    MDB --> DB
    DB --> MDB
    MDB --> Source
    Source --> Load
    Load --> Model
    Model --> Cache
    VF --> Read
    Read --> Cache
```

`ApiCallsForVariantFilter` uses `apply_plugin_request_scoped()`. The host clones the registered plugin and releases the plugin-manager mutex before protocol setup and execution. This is required because the load operation resolves `MolgenDB` while the VariantFilter request is in progress.

## REST routes

The routes are compiled into `UserApi`, but successful execution also requires the `function_modules` mappings.

| Method | Path           | Plugin function | Purpose                                                             |
| ------ | -------------- | --------------- | ------------------------------------------------------------------- |
| `POST` | `/loadSnvData` | `LoadSnvData`   | validate patient IDs, load SNV data, and publish a cache generation |
| `GET`  | `/getSnvCache` | `GetSnvCache`   | return the current session's diagnostic SNV cache                   |

Example request:

```json
{
  "patient_ids": [
    "00000000-0000-0000-0000-000000000001",
    "00000000-0000-0000-0000-000000000002"
  ]
}
```

The REST layer rejects empty and duplicate patient lists. The internal plugin request additionally carries a session key and the authenticated user ID.

## Plugin functions

| Function      | Internal user function | Repository   | Access type | Operation |
| ------------- | ---------------------- | ------------ | ----------- | --------- |
| `LoadSnvData` | `SNVLOAD`              | `RESULTREPO` | `Unknown`   | Load      |
| `GetSnvCache` | `SNVCACHE`             | `RESULTREPO` | `Unknown`   | Load      |

`Unknown` is deliberate here: the plugin builds a local operation. `LoadSnvDataOperation` then obtains data through `MolgenSnvSource`, which explicitly creates a database protocol for `MolgenDB`.

Unknown function names are converted into an `UnsupportedOperation` that returns a descriptive error.

## Load and publication semantics

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant VF as VariantFilter
    participant S as MolgenSnvSource
    participant M as MolgenDB
    participant Cache as Session cache

    C->>VF: patient_ids + authenticated user + session key
    VF->>Cache: begin_load() -> ticket
    VF->>S: load(user, patient_ids)
    S->>M: SNVLOAD database protocol
    M-->>S: raw_data + analysis selections
    S-->>VF: SnvLoadReadResult
    alt analysis missing for any patient
        VF->>Cache: abort_load(ticket)
        VF-->>C: status=not_loaded; previous generation unchanged
    else all selections present and model valid
        VF->>VF: validate raw relationships and derive VariantMap
        VF->>Cache: publish(ticket, dataset)
        VF-->>C: status=loaded, load_id, generation, counts, warnings
    end
```

Important behavior:

- a cache entry belongs to one session key and one user;
- a newer load attempt prevents an older parallel attempt from overwriting it;
- publication is atomic: validation or source failures leave the previous generation unchanged;
- if any patient has no selected analysis, the entire attempt is not published;
- the current source temporarily auto-selects one analysis and reports `TEMPORARY_ANALYSIS_AUTO_SELECTION` warnings;
- the response reports selected patients, variant count, annotation names, serialized cache size, duration, and warnings.

## Cache model

`InMemorySnvCache` is a process-global `OnceLock` containing a mutex-protected map keyed by session key. Each session state tracks the latest attempt, current generation, active ticket, and current dataset.

The cache is:

- process-local;
- memory-only;
- lost on restart;
- not shared between backend replicas;
- isolated by session and checked against the authenticated user for reads;
- cleared through an internal `SnvCacheCommand::Clear` during session cleanup.

`GET /getSnvCache` returns validated raw data and the derived variant map. The source explicitly labels this endpoint as a temporary diagnostic/integration contract, not the long-term filtered-data API.

## Configuration

Add both mappings to every configuration that should expose the SNV routes:

```json
{
  "function_modules": [
    [{ "key": "LoadSnvData" }, "VariantFilter"],
    [{ "key": "GetSnvCache" }, "VariantFilter"]
  ]
}
```

The database side must also stage and configure `MolgenDB` because `MolgenSnvSource` depends on it.

## Build and tests

```bash
cargo build -p VariantFilter
cargo build -p VariantFilter --release
cargo test -p VariantFilter
```

The crate contains tests for:

- protocol construction and unsupported functions;
- lifecycle and operation cloning;
- atomic publication and abort behavior;
- stale parallel loads;
- session isolation and ownership;
- cache clearing;
- SNV raw-model validation and relationship integrity;
- annotation preservation, variant maps, and serialization footprint;
- dynamic-library loading.

Python helpers under `python/` exercise fixture upload workflows and coverage adaptation; they are not a replacement for the Rust test suite.

## Known limitations and source inconsistencies

- `UserApi`'s login-enabled SNV routes access `authorized.user.session_key`, but the uploaded `AuthenticateToken` struct does not define a `session_key` field. The login-enabled source must be reconciled before it can compile and use session-scoped caching as documented.
- `VariantFilter` is missing from the checked-in default/deployment mappings, even though the routes and crate exist.
- The current analysis selection is temporary and should be replaced by an explicit UI/API selection contract.
- The cache can contain sensitive genetic data in process memory and the diagnostic endpoint returns the complete validated raw dataset. Apply strict authorization, memory limits, retention rules, and logging discipline.
- Cache cleanup is best-effort and does not survive process crashes.
- `Send` and `Sync` are implemented manually with `unsafe`.
- Dynamic Rust plugin ABI and library-handle lifetime limitations described in the main README still apply.

## Source layout

```text
Plugins/VariantFilter/
├── Cargo.toml
├── python/
├── src/
│   ├── Application/          # loading, source adapter, session cache
│   ├── Domain/               # authoritative SNV model and variant map
│   ├── Functions/            # protocol factory
│   ├── Operations/           # LoadSnvData and GetSnvCache
│   └── lib.rs
└── tests/
```

## Related documentation

- [EZF-Backend REST API](../../README.md#rest-api)
- [EZF-Backend plugin system](../../README.md#plugin-system)
- [MolgenDB plugin](../Database/MolgenDB/README.md)
