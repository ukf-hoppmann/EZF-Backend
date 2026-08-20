# Project-specific agent rules

These rules are additional to `AGENTS.md` and specific to EZF-Backend's actual
architecture (layering, plugin contract, concurrency, error handling,
security). They were derived collaboratively from a review of the real code
(`BackendSrv`, `Infrastructure`, `UserApi`, `UseCases`, `Entities`, `Common`,
`Plugins/*`) and the existing audits under `docs/audits/`. Where a rule
conflicts with a concrete task, `ARCH-GOV-001` governs how that conflict is
handled — it is not resolved silently.

## System overview (for orientation)

```
BackendSrv (entry point / CLI)
  -> Infrastructure::MainSetup (loads deployment/config.json, global singletons, logger)
  -> UserApi (Rocket routes, login_required / no_login_required variants)
  -> UseCases (ApplyPatientManager / Plugin::Factory orchestrate domain operations)
  -> Infrastructure::BuildOperationHandler (File vs. Database request per KindOfDataAccessType)
  -> Entities (data / repository types)
  -> Common (logging, SQL building, helpers)
  -> Plugins/* (domain logic and DB access, loaded dynamically via libloading)
```

Each plugin implements `IPlugin` + `IDomain`, is loaded as a `cdylib` via
`declare_plugin!`, and is addressed by name/function-key strings resolved
through `Config/*.json`'s `function_modules`. `VariantFilter`
(`Plugins/VariantFilter/`) is the newest and cleanest example of this
contract and is used as the reference implementation throughout this file.

### Architecture classification (`ARCH-GOV-002`, informational)

Verified against the actual `Cargo.toml` dependency graph, not folder names.
Real compile-time dependencies:

```
Common  <-  Entities  <-  UseCases  <-  Infrastructure  <-  UserApi  <-  BackendSrv
                              ^                                 ^
                              +--------------- Plugins/* -------+   (never linked in;
                                                                     loaded at runtime
                                                                     via libloading)
```

| Crate | depends on |
|---|---|
| `Common` | nothing internal (only `odbc`, `welds`) |
| `Entities` | `Common` |
| `UseCases` | `Common`, `Entities` — **not** `Infrastructure` |
| `Infrastructure` | `Common`, `Entities`, `UseCases` |
| `UserApi` | `Common`, `Entities`, `UseCases`, `Infrastructure` |
| `BackendSrv` | all four above (composition root) |
| `Plugins/*` (all five) | `Common`, `Entities`, `UseCases`, `Infrastructure` |

**Classification: Onion/Clean Architecture (Dependency Rule: dependencies
point inward, `UseCases` never depends on `Infrastructure`) combined with a
Ports & Adapters mechanism for how outer code plugs into the core** — not a
textbook instance of either on its own, and not classic N-tier (in N-tier the
business layer would depend on the data-access layer directly; here it's
inverted).

- **Core (the "onion center"):** `Entities` (domain data types) +
  `UseCases` (application/domain services, and the "ports": the traits
  `IPlugin`, `IDomain`, `IOperation`, `IResponse`, `IDataSource`, plus the
  `Protocol` type). The core has zero knowledge of any concrete
  infrastructure or plugin.
- **Primary/driving adapter:** `UserApi` — REST calls drive into the core via
  `ApplyPatientManager`/`Plugin::Factory::apply_plugin*`.
- **Secondary/driven adapters, two different wiring styles:**
  1. **Callback injection** — `Infrastructure::MainSetup::prepare_startup()`
     passes its own `BuildOperationHandler` function into
     `UseCases::ApplyPatientManager(...)` as a parameter; `UseCases` never
     imports `Infrastructure`.
  2. **Dynamic runtime loading** — `Plugins/*` are not in `BackendSrv`'s
     dependency list at all; they are separate `cdylib` crates loaded by
     name/path at runtime via `libloading` (`PluginManager`), looser than a
     typical compile-time DI-wired hexagonal adapter.
- **Shared kernel, not a ring:** `Common` (logging, SQL helpers) sits below
  everything and is used directly by any layer, including the core — this is
  a deliberate impurity relative to a textbook onion, not a defect.

This classification is descriptive (documents what already exists) and
directly informs how new plugins should be built — see
`Plugins/VariantFilter` as the reference internal layout, described next.

## `ARCH-GOV-001` — Conflict protocol (overrides nothing, governs everything below)

When implementation work hits a contradiction between the task, this file,
`AGENTS.md`/harness policy, or the observable architecture: **do not decide
alone**. Report explicitly:

1. What the concrete conflict is (file/location, which rule vs. which
   expectation).
2. The suspected cause — one of three categories:
   - The harness/policy rule is miscalibrated here → the harness needs
     adjusting.
   - This specific task/decision doesn't fit the architecture → the
     task/decision needs adjusting.
   - The architecture doesn't cover this case or is outdated → the
     architecture needs extending/replanning.
3. A proposal — but leave the actual decision to the human.

## Plugin contract & extension (`ARCH-PLUG-*`)

- **`ARCH-PLUG-001` (MUST):** Every new or meaningfully changed plugin
  overrides `IPlugin::buildProtocol` with a safe fallback for unknown
  function names (reference:
  `Plugins/VariantFilter/src/Functions/mod.rs::FunctionFactory::CreateProtocol`
  → `BuildUnsupportedFunction`). The inherited default
  (`unimplemented!()` in `UseCases/src/Interfaces/IPlugin.rs`) must not be
  left un-overridden — it crashes the process on an unknown function call.
- **`ARCH-PLUG-002` (note, not a rule):** The `"db|params"`-split delegation
  block is currently duplicated verbatim in three places
  (`UseCases/src/PatientManager.rs`, `Plugins/VariantFilter/src/lib.rs`,
  `Plugins/ProcessTracker/src/lib.rs`). This does not violate plugin
  independence (it only references `UseCases`, never another plugin crate),
  but should eventually be extracted into a shared helper in `UseCases`.
  **Status:** The old config-based `function_modules` mechanism (calling
  plugins via internal `buildProtocol`) remains for backward-compatible internal
  domain operations. New REST-facing plugin endpoints use the REST contract
  below (`ARCH-API-*`) instead. Extraction is no longer deferred but has lower
  priority now that REST functions are plugin-declared.
- **`ARCH-PLUG-003` (note, not a rule):** The plugin-name string must stay
  textually in sync across four independent places (caller string,
  `function_modules` JSON entry, the `"db|params"` prefix, the plugin's
  directory name) with no type-level enforcement. Known risk for internal
  protocol-based calls, **not applicable** to REST-declared endpoints which
  use the `PluginManifest` name as the single source of truth.
- **`ARCH-PLUG-004` (MUST):** Plugin development does **not** change code
  outside its own plugin crate without asking first — in particular not
  `UseCases`, `Infrastructure`, `Entities`, `Common`, or `UserApi`. Changes to
  shared/core code require explicit confirmation before implementation, even
  when they seem technically obvious (e.g. the helper extraction mentioned in
  `ARCH-PLUG-002`).
- **`ARCH-PLUG-005` (MUST):** New plugins follow `Plugins/VariantFilter`'s
  internal four-module layout, mirroring the same onion-style dependency rule
  used by the outer application (see `ARCH-GOV-002`), one level deeper inside
  the plugin crate:
  - **`Domain/`** — pure data model and validation logic for the plugin's own
    concepts. No imports of `UseCases`, `Infrastructure`, `Entities`, or any
    database/plugin-framework type — only `serde`/`chrono`/`std`/`uuid`-style
    dependencies. Must not know it is running inside a plugin.
    (Reference: `Plugins/VariantFilter/src/Domain/{raw_data,annotation,variant_map}.rs`.)
  - **`Application/`** — orchestrates use cases: composes `Domain` types,
    drives I/O (DB calls via `UseCases::ApplyPatientManager`/
    `Infrastructure::BuildOperationHandler`, or delegation to another plugin),
    owns any plugin-local cache/session state. Imports `Domain`; never
    imported by `Domain`. (Reference:
    `Plugins/VariantFilter/src/Application/{cache,source,load}.rs`.)
  - **`Operations/`** — the outermost layer, implementing `IOperation` per
    supported function. Each `apply()` is a thin wrapper that composes
    `Application` functions/types and converts the result into an
    `IResponse`. Does not implement business logic itself and does not
    import `Domain` directly — only through `Application`'s public types.
    (Reference: `Plugins/VariantFilter/src/Operations/{LoadSnvData,GetSnvCache,Unsupported}.rs`.)
  - **`Functions/`** — a small, isolated protocol-name-parsing adapter
    (function-name string → `Protocol`), wired in only from the crate's
    `lib.rs`. Imports neither `Domain`, `Application`, nor `Operations`.
    Implements the `ARCH-PLUG-001` fallback for unrecognized function names.
    (Reference: `Plugins/VariantFilter/src/Functions/{mod,Builder}.rs`.)

  Dependency direction is one-way and must stay acyclic:
  `Operations -> Application -> Domain`, with `Functions` parallel and
  self-contained. A plugin too small to need a real `Domain` module (e.g. one
  with no meaningful internal data model) may omit it, but must not put
  business logic in `Operations` to compensate — flag that case via
  `ARCH-GOV-001` instead of deciding alone.

## Dynamic REST API (`ARCH-API-*`)

Plugins can declare HTTP endpoints via `PluginManifest` + `PluginEndpointDescriptor`
without modifying `UserApi` code. This is implemented in contract version 5
(`InstantiateV5`). See `docs/REST_API_ARCHITECTURE_DE.md` (Abschnitte 1-10) for
the complete specification and step-by-step endpoint creation guides.

- **`ARCH-API-001` (MUST):** New business-logic REST endpoints are declared via
  `PluginManifest::endpoints` + `PluginEndpointDescriptor`, not by adding routes
  to `UserApi` or `StaticApi`. Each endpoint descriptor names its HTTP method,
  path, tag, summary, query/body parameters, media types, and size limits. The
  plugin implements `IPlugin::handle_endpoint()` to process
  `PluginEndpointRequest` and return `PluginEndpointResponse` (or error). All
  Rocket and framework types are hidden from plugins; only framework-neutral
  types flow across the boundary.
  (Reference: `UseCases/src/Interfaces/IPlugin.rs`, `UseCases/src/Plugin/ApiContract.rs`,
  `Plugins/ProcessTracker/src/Api/mod.rs`, `Plugins/VariantFilter/src/Api/mod.rs`.)

- **`ARCH-API-002` (MUST):** `UserApi` remains the sole owner of Rocket,
  HTTP, CORS, OpenAPI, Swagger UI, login, session, and authorization. Plugins
  declare endpoints and implement business logic; `UserApi` publishes, secures,
  and documents them. No plugin shall import `UserApi` or return `rocket::Route`.
  No plugin shall issue HTTP status codes or Content-Type headers directly —
  these are set by `PluginRouteFactory` and validated by `PluginEndpointHandler`
  after the plugin returns.
  (Reference: `UserApi/src/RestApi/DynamicApi/mod.rs::PluginEndpointHandler`,
  `UserApi/src/ApiHelper/ApiStartUp.rs::prepareRocketRoutes`.)

- **`ARCH-API-003` (MUST):** Reserved static routes (login, logout, session
  check, master data, version, OpenAPI, Swagger) cannot be overridden by any
  plugin. `PluginCatalog::from_manifests()` validates the catalog and rejects
  endpoints that collide with reserved paths or that form duplicates with other
  plugins. A plugin endpoint validation failure at startup prevents Rocket from
  launching.
  (Reference: `UseCases/src/Plugin/ApiContract.rs::is_reserved_route`,
  `UseCases/src/Plugin/ApiContract.rs::PluginCatalog::from_manifests`.)

- **`ARCH-API-004` (MUST):** Structural changes to `IPlugin`, `PluginManifest`,
  or `PluginEndpointDescriptor` increment `PLUGIN_CONTRACT_VERSION` and the
  constructor symbol (e.g., `InstantiateV5` → `InstantiateV6`) at the same time.
  Host and all plugins must then be built together with matching versions.
  Existing plugin binaries compiled for an earlier version are incompatible and
  must be removed from the deployment and plugin directories before startup.
  (Reference: `UseCases/src/Plugin/ApiContract.rs::PLUGIN_CONTRACT_VERSION`,
  `UseCases/src/Interfaces/IPlugin.rs::declare_plugin!`,
  `UseCases/src/Plugin/PluginManager.rs::load_plugin`.)

- **`ARCH-API-005` (MUST):** Query parameters are declared explicitly in the
  manifest (`query_parameters` vector with name, required/optional, description,
  example, and multiline hint). The plugin receives the raw query string from
  `PluginEndpointRequest::raw_query` and must parse/validate it. OpenAPI schema
  and Swagger UI multiline rendering are generated from the descriptor, not from
  plugin code.
  (Reference: `Plugins/VariantFilter/src/Api/mod.rs::manifest()`,
  `UserApi/src/RestApi/DynamicApi/mod.rs::openapi_query_parameter`,
  `docs/REST_API_ARCHITECTURE_DE.md` section 7.3.)

- **`ARCH-API-006` (MUST):** POST/PUT request bodies must declare `consumes`
  (media type) and `max_body_bytes` (size limit, 1 to `MAX_PLUGIN_REQUEST_BODY_BYTES`).
  Optionally declare a `request_body_example` JSON value for Swagger UI. The
  plugin receives raw bytes and must deserialize and validate them; the framework
  validates content-type, size, and status/content-type of responses.
  (Reference: `UseCases/src/Plugin/ApiContract.rs::PluginEndpointDescriptor`,
  `UserApi/src/RestApi/DynamicApi/mod.rs::read_request_body`, `read_plugin_response`.)

- **`ARCH-API-007` (MUST):** Plugins do **not** log raw tokens, session IDs, or
  JWT signatures. Authentication is handled entirely by `UserApi` before calling
  the plugin. The plugin receives only a sanitized `PluginPrincipal` with
  user_id, username, groups, and an opaque session_id (derived from the session
  cookie via SHA-256 + URL-safe Base64, not reversible). Plugins may use
  session_id as a cache key but never as a token.
  (Reference: `UserApi/src/RestApi/DynamicApi/mod.rs::authenticated_principal`,
  `UseCases/src/Plugin/ApiContract.rs::PluginPrincipal`,
  `docs/REST_API_ARCHITECTURE_DE.md` sections 6 and 12.)

- **`ARCH-API-008` (note, known limitation):** Plugin endpoint calls are
  currently serialized by a global `Mutex` in `Factory::handle_endpoint()`.
  Long-running operations block other plugins. This is **not** a template for
  new code — see `ARCH-CONC-001`. A future optimization should release the
  lock before I/O and plugin execution. This is recorded in
  `docs/REST_API_ARCHITECTURE_DE.md` section 13 (known limitations).

## State & concurrency (`ARCH-CONC-*`)

- **`ARCH-CONC-001` (MUST):** The default is to never hold a global lock
  (Mutex/singleton) across a long operation (DB access, plugin `apply()`,
  other I/O) — take the needed state out as an owned copy under a short lock,
  release the lock, then work on the copy (reference pattern:
  `apply_plugin_request_scoped` in `UseCases/src/Plugin/mod.rs`). A lock may
  deliberately be held across a longer operation when real exclusivity is
  actually wanted for business reasons (e.g. nobody else should be able to
  change the data while it's still being worked on) — but only as an
  **explicit, justified decision documented in a code comment**, not as an
  unexamined default, and with awareness of the deadlock risk from
  reentrancy (never re-enter the same lock from the same thread). `apply_plugin`
  and `ApplyPatientManager` currently hold their lock across I/O **without
  documented justification** — that is a known legacy risk, not automatically
  a valid example of "deliberately wanted exclusivity".
- **`ARCH-CONC-002` (SHOULD):** When new code introduces its own cache/session
  state that can be written by multiple concurrent requests, use the ticket
  pattern (reference: `InMemorySnvCache`,
  `Plugins/VariantFilter/src/Application/cache.rs` —
  `begin_load`/`publish`/`abort_load`, generation counter, stale-load
  detection).
- **`ARCH-CONC-003` (MUST):** No new global `OnceLock`/`Mutex` singleton
  without an explicit justification in a code comment. New state defaults to
  local/scoped. The existing 9 singletons stay as they are but are not a
  template for adding more.

## Error handling (`ARCH-ERR-*`)

- **`ARCH-ERR-001` (MUST):** Two error paths stay deliberately separate:
  `anyhow::Result::Err` for technical/infrastructural failures (DB
  unreachable, parsing failure, programming error); `Ok(response)` with an
  `ERRORREPO` repository + `ErrorData` payload for business/expected failures
  (invalid input, record not found). New code decides consciously which case
  applies instead of mixing them arbitrarily.
- **`ARCH-ERR-002` (MUST):** New or changed REST routes translate failures
  into real HTTP status codes via `NetworkResponse` (reference:
  `loadSnvData`/`getSnvCache` in `UserApi/src/RestApi/ApiDef.rs`). The
  "always HTTP 200, error only in the JSON body" pattern (`persist_error`) or
  the "error is silently dropped" pattern (`json_optional`,
  `Json(result.ok())`) is no longer a template for new/changed routes;
  unchanged legacy routes keep their current behavior for now.
- **`ARCH-ERR-003` (SHOULD):** New/changed code in plugin and API paths
  avoids `unwrap()`/`expect()`/`panic!()`/`unimplemented!()`/`todo!()`; use
  `match`/`?`/`anyhow::anyhow!(...)` with a descriptive message instead
  (reference: `VariantFilter::IDomain::apply`, zero unwrap/panic in shipped
  code, versus `Panels::apply`'s `.unwrap()` at the structurally equivalent
  spot).

## Security baseline (`ARCH-SEC-*`)

Apply wherever relevant to the change at hand — not every rule touches every
change:

- **`ARCH-SEC-001` (MUST):** No new secrets/API keys/passwords committed to
  code or config files.
- **`ARCH-SEC-002` (MUST):** No tokens, session IDs, JWT signatures, or other
  security-sensitive raw values logged in plaintext.
- **`ARCH-SEC-003` (MUST):** New SQL building blocks (column/table names,
  `ORDER BY`, etc.) are built only from a fixed allowlist, never directly from
  request strings.
- **`ARCH-SEC-004` (MUST):** New file-path construction from request
  parameters is normalized/validated (path-traversal protection).
- **`ARCH-SEC-005` (MUST):** The `no_login_required` feature is not extended
  by new code (no additional unauthenticated write endpoints).
- **`ARCH-SEC-006` (MUST):** New or changed auth-relevant code paths validate
  token expiry/signature fully; no unvalidated `unwrap()` on auth claims.

## References

- `docs/REST_API_ARCHITECTURE_DE.md` — complete REST API specification covering
  static vs. dynamic endpoints, plugin manifest and contract, request/response flow,
  OpenAPI integration, startup sequence, and step-by-step guides for adding new
  endpoints (both static and plugin-declared). **Primary reference for `ARCH-API-*`.**
- `docs/audits/architecture-report.md` — system overview and maintainability
  findings this file's rules are grounded in.
- `docs/audits/risk-register.md` — concrete existing risks (R-001..R-018)
  referenced by the security baseline above.
- `docs/audits/refactoring-roadmap.md` — phased remediation plan; Phase 3
  ("Architecture and extensibility") is the source for the plugin-contract
  deferrals above.
- `docs/TODO.md`, item `EZF-EFI-S-007` — plugins declaring REST functions
  themselves; **resolved** via the dynamic REST API implementation. The old
  config-based internal `function_modules` mechanism remains for backward-compatible
  domain-operation calls but is not a template for new REST endpoints.
