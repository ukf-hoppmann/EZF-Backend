# Static and Dynamic REST API Architecture

[Project README](../README.md) · [Deutsche Version](REST_API_ARCHITECTURE_DE.md)

**Project baseline:** EZF-Backend 3.5.0
**Scope:** Rocket startup, static routes in `UserApi`, dynamic plugin routes, the plugin contract, authentication and authorization, OpenAPI/Swagger, and the process for adding endpoints.

> [!IMPORTANT]
> The current source uses `PLUGIN_CONTRACT_VERSION = 8`, the `InstantiateV2` constructor, declarative query metadata, and the generic `IPlugin::on_session_closed()` lifecycle callback. Host and plugin libraries must be rebuilt and deployed together. The logical plugin contract version (`8`) and the binary ABI version (`2`) are independent. JSON contract changes require a logical contract-version change; changes to the C-compatible layout or calling convention require a new ABI version and constructor symbol. ABI V2 also carries a per-call cooperative cancellation token; stale libraries that do not expose `InstantiateV2` are rejected.

## 1. Purpose and architectural principles

EZF-Backend combines two kinds of REST endpoints:

- **Static endpoints** are defined in `UserApi` at compile time. They belong to the platform, login/session handling, or platform services such as UI logging.
- **Dynamic endpoints** are described and executed by domain plugins through a framework-neutral manifest. During startup, `UserApi` turns those descriptors into Rocket routes and merges them into the central OpenAPI document. `PatientMaster` owns the patient master-data endpoints.

The central boundary is:

```text
The plugin describes and executes the domain endpoint operation.
UserApi publishes, authenticates, and authorizes the HTTP endpoint.
```

This yields five mandatory rules:

1. `UserApi` remains the sole owner of Rocket, HTTP, CORS, OpenAPI, Swagger, login, sessions, and authorization.
2. Plugins do not return `rocket::Route` objects and do not depend on `UserApi`.
3. A domain plugin exports a `PluginManifest`, `PluginEndpointDescriptor` values, and `handle_endpoint()`.
4. The `PluginManager` loads API plugins before Rocket starts and creates a validated `PluginCatalog`.
5. `PatientMaster` is the business owner of patient-list, patient-count, and patient-persistence behavior. These endpoints are dynamic plugin endpoints; `UserApi` remains their HTTP/security publication boundary.

## 2. Component overview

```mermaid
flowchart TB
    BackendSrv["BackendSrv\nprocess startup and CLI"]
    Config["ApplicationConfig::MainConfig\ndeployment, OIDC, CORS, authorization"]
    PluginManager["PluginManager\nlibraries and lifecycle"]
    Catalog["PluginCatalog\nendpoints"]

    UserApi["UserApi\nRocket and security boundary"]
    StaticApi["Static API\nlogin, sessions, UI logging"]
    RouteFactory["PluginRouteFactory\nmanifest → Rocket/OpenAPI"]
    DynamicHandler["PluginEndpointHandler\nrequest/response bridge"]
    PluginHost["PluginHost\nABI invocation and lifecycle"]
    Auth["AuthorizeToken\nsession and UMA"]
    Swagger["OpenAPI + Swagger UI"]

    PatientMaster["PatientMaster\npatient master-data domain"]
    ProcessTracker["ProcessTracker\nprocess domain API"]
    VariantFilter["VariantFilter\nSNV API"]
    Panels["Panels\ncurrently no public API"]
    DatabaseContracts["DatabaseContracts\nneutral DB requests/results"]
    MolgenDB["MolgenDB\ndata source"]
    Onkostar["Onkostar\ndata source"]

    BackendSrv --> Config
    BackendSrv --> PluginManager
    PluginManager --> Catalog
    PluginManager --> ProcessTracker
    PluginManager --> VariantFilter
    PluginManager --> Panels
    PluginManager --> MolgenDB
    PluginManager --> Onkostar

    BackendSrv --> UserApi
    Catalog --> RouteFactory
    UserApi --> StaticApi
    UserApi --> RouteFactory
    UserApi --> Auth
    UserApi --> Swagger
    RouteFactory --> DynamicHandler
    DynamicHandler --> PluginHost

    PluginHost --> PatientMaster
    PluginHost --> ProcessTracker
    PluginHost --> VariantFilter
    PluginHost --> Panels
    PatientMaster --> DatabaseContracts
    ProcessTracker --> DatabaseContracts
    VariantFilter --> DatabaseContracts
    DatabaseContracts --> MolgenDB
```

### Responsibilities

| Component            | Responsibility                                                                                         |
| -------------------- | ------------------------------------------------------------------------------------------------------ |
| `BackendSrv`         | Process startup, CLI, configuration, and starting `UserApi`                                            |
| `UserApi`            | Rocket instance, mount points, login, sessions, request guards, CORS, OpenAPI, Swagger, HTTP responses |
| `StaticApi/mod.rs`   | Static platform Rocket handlers, Swagger assets, and login/session routes                              |
| `ApiStartUp.rs`      | Plugin preload, catalog retrieval, route and OpenAPI construction, Rocket launch                       |
| `PluginRouteFactory` | Translate plugin endpoint descriptors into Rocket routes and OpenAPI operations                        |
| `PluginManager`      | Discover, load, initialize, retain, and unload libraries; rebuild the catalog                          |
| `PluginCatalog`      | Unique ownership of `(method, path)` pairs                                                             |
| Domain plugin        | Manifest, query/body validation, domain dispatcher, and response creation                              |
| Database plugin      | Persistence and data access; normally no public REST API                                               |

## 3. Endpoint ownership

### 3.1 Static platform, login, and session routes

These routes remain in the static `UserApi` module:

| Method    | Path               | Mount point        | Purpose                                                                      |
| --------- | ------------------ | ------------------ | ---------------------------------------------------------------------------- |
| `GET`     | `/login`           | server root        | Start the OIDC Authorization Code Flow                                       |
| `GET`     | `/redirect`        | server root        | OIDC callback, state validation, and token exchange                          |
| `GET`     | `/logout`          | server root        | Post-logout redirect                                                         |
| `GET`     | `/isAuthenticated` | server root        | Validate the current session                                                 |
| `GET`     | `/getLoginUrl`     | `baseUrlExtension` | Return the login URL; currently excluded from OpenAPI                        |
| `GET`     | `/getLogoutUrl`    | `baseUrlExtension` | Return the provider logout URL                                               |
| `GET`     | `/getlogout`       | `baseUrlExtension` | Remove backend session and cookie                                            |
| `GET`     | `/version`         | `baseUrlExtension` | Backend version                                                              |
| `GET`     | `/pluginCatalog`   | `baseUrlExtension` | JSON list of manifests for Domain plugins that declare at least one endpoint |
| `OPTIONS` | `/<_..>`           | server root        | CORS preflight                                                               |
| `GET`     | `/openapi.json`    | `baseUrlExtension` | Merged OpenAPI document                                                      |
| `GET`     | `/docs`            | `baseUrlExtension` | Swagger UI                                                                   |

Login, Keycloak/LDAP brokering, JWKS validation, token refresh, session cookies, and UMA authorization remain entirely inside `UserApi`.
The plugin catalog endpoint reads the registered runtime catalog and returns only Domain-plugin manifests that declare at least one endpoint, as a JSON array ordered by plugin name. Data-source plugins and endpoint-less Domain plugins are omitted. Filtering is local to this HTTP endpoint; the host instance catalog remains unchanged. The route is reserved to the static API so a plugin cannot shadow it.

### 3.2 PatientMaster domain endpoints

`PatientMaster` owns the patient master-data behavior and publishes these endpoints through its plugin manifest:

| Method | Path                | Owner           | Responsibility                                   |
| ------ | ------------------- | --------------- | ------------------------------------------------ |
| `GET`  | `/getTableRowCount` | `PatientMaster` | Filter-aware patient row count                   |
| `GET`  | `/getPatientList`   | `PatientMaster` | Filter-aware patient list and identifier mapping |
| `POST` | `/persistPatient`   | `PatientMaster` | Patient persistence                              |

These endpoints are required at API startup. If the `PatientMaster` plugin is missing or does not register the required paths, API startup fails closed. They are not implemented as static handlers in `UserApi`.

`POST /persistLogFromUi` remains a static platform endpoint and is handled by `StaticApi::persistLogFromUi`.

### 3.3 Other dynamic domain endpoints

`ProcessTracker` currently exports:

```text
GET  /getProcessListById
GET  /getProcessById
GET  /getFormById
GET  /getRecursiveFormById
GET  /getFieldExtension
GET  /getViewByProcessIdRowCount
GET  /getViewByProcessId
POST /persistProcessTemplate
POST /persistProcessForm
POST /persistRecursiveProcessForm
```

`VariantFilter` exports:

```text
POST /loadSnvData
GET  /getSnvCache
POST /filterSnvData
```

`POST /filterSnvData` accepts the typed `FilterSettings` payload documented in
[`guides/variant-filter-contract.md`](guides/variant-filter-contract.md) and
returns a complete filtered subset of the current session's SNV cache.

`Panels`, `MolgenDB`, and `Onkostar` currently expose no public REST endpoints. Database plugins remain infrastructure and should not publish database details as an HTTP contract.

## 4. Startup sequence

```mermaid
sequenceDiagram
    participant Main as BackendSrv
    participant Config as MainConfig value
    participant PM as PluginManager
    participant PL as Dynamic plugins
    participant CAT as PluginCatalog
    participant API as UserApi
    participant Rocket

    Main->>Config: Load configuration value
    Main->>API: startApi(swagger, AppState(config))
    API->>PM: load_plugins_with_policy(plugin_root)
    PM->>PL: Open library
    PM->>PL: InstantiateV2()
    PM->>PL: on_load()
    PM->>PL: manifest()
    PM->>CAT: Validate and catalog manifests
    CAT-->>API: plugin_catalog()
    API->>API: Build static routes and static OpenAPI
    API->>API: Extend OpenAPI with plugin operations
    API->>API: Mark query parameters as multiline
    API->>API: Build plugin routes
    API->>Rocket: Mount static and dynamic routes
    API->>Rocket: Configure CORS, OIDC state, and Swagger
    Rocket-->>Main: Server running
```

The current flow in `ApiStartUp.rs` is:

1. Load Rocket configuration through `Config::figment()`.
2. Read the main configuration.
3. Scan the plugin directory through the explicitly owned `PluginHostInstance::load_plugins_with_policy()`; the result contains the load report and required/optional failures.
4. Retrieve the fully validated `PluginCatalog`.
5. Use `openapi_get_routes_spec!` to build static routes and the static OpenAPI document.
6. Add static metadata.
7. Insert dynamic plugin operations into the same OpenAPI document.
8. Mark the combined query parameters as multiline.
9. Build dynamic Rocket routes from the catalog.
10. Create exactly one `/openapi.json` route.
11. Mount routes below `baseUrlExtension`; login routes remain at the server root.
12. Attach Swagger UI and CORS.
13. Launch Rocket.

### Plugin loading

The `PluginManager` searches for platform-specific libraries:

```text
Linux:   *.so
macOS:   *.dylib
Windows: *.dll
```

During loading it verifies the constructor, `on_load()`, runtime name, and manifest. The `libloading::Library` handle is retained alongside the plugin object so that the library cannot be unloaded while its VTable or methods are still in use.

## 5. PatientMaster endpoint request flow

```mermaid
sequenceDiagram
    participant Client
    participant Rocket
    participant Guard as AuthorizeToken
    participant Dynamic as PluginEndpointHandler
    participant Host as PluginHostInstance
    participant PM as PatientMaster
    participant DB as MolgenDB capability

    Client->>Rocket: HTTP request to patient endpoint
    Rocket->>Dynamic: Dispatch dynamic endpoint
    Dynamic->>Guard: Validate session and permission
    Guard-->>Dynamic: Authenticated principal
    Dynamic->>Host: handle_endpoint(request)
    Host->>PM: Invoke plugin ABI
    PM->>PM: Validate query/body and apply patient-domain rules
    PM->>DB: DatabaseContracts query/execute
    DB-->>PM: Neutral database result
    PM-->>Host: PatientMaster response
    Host-->>Dynamic: Endpoint response
    Dynamic-->>Client: HTTP response
```

Static handlers use Rocket types directly for platform-owned routes. Patient endpoints instead use the framework-neutral `PluginEndpointRequest`/`PluginEndpointResponse` contract; their query validation, filter interpretation, SQL, and result mapping are owned by `PatientMaster`.

## 6. Dynamic endpoint request flow

```mermaid
sequenceDiagram
    participant Client
    participant Rocket
    participant Dynamic as PluginEndpointHandler
    participant Guard as AuthorizeToken
    participant Host as PluginHostInstance
    participant Plugin

    Client->>Rocket: Request to plugin path
    Rocket->>Dynamic: Generic handler
    Dynamic->>Guard: Validate session and UMA
    Guard-->>Dynamic: AuthenticateToken
    Dynamic->>Dynamic: Validate Content-Type and body limit
    Dynamic->>Dynamic: Build PluginPrincipal and PluginEndpointRequest
    Dynamic->>Host: handle_endpoint(request)
    Host->>Plugin: IPlugin::handle_endpoint(request)
    Plugin-->>Host: PluginEndpointResponse / PluginEndpointError
    Host-->>Dynamic: Result
    Dynamic->>Dynamic: Validate status, Content-Type, and headers
    Dynamic-->>Client: Rocket response
```

The generic handler passes only a sanitized context to the plugin:

```rust
pub struct PluginEndpointRequest {
    pub endpoint_id: String,
    pub method: PluginHttpMethod,
    pub raw_path: String,
    pub base_path: String,
    pub raw_query: Option<String>,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
    pub principal: PluginPrincipal,
}
```

`PluginPrincipal` contains user ID, display names, groups, and an opaque ID derived from the session cookie. JWTs, Keycloak secrets, LDAP tokens, and the raw cookie value are never forwarded to plugins.

## 7. Plugin contract

### 7.1 `IPlugin`

The domain contract stays framework-neutral:

```rust
pub trait IPlugin: Send + Sync + 'static {
    fn manifest(&self) -> PluginManifest;

    fn handle_endpoint(
        &self,
        request: PluginEndpointRequest,
        cancellation: &PluginCancellation,
    ) -> Result<PluginEndpointResponse, PluginEndpointError>;

    fn name(&self) -> String;
    fn to_box(&self) -> Box<dyn IPlugin>;
    fn on_load(&mut self) -> bool;
    fn on_unload(&mut self, cancellation: &PluginCancellation) -> bool;

    fn on_session_closed(
        &self,
        context: &PluginSessionContext,
        cancellation: &PluginCancellation,
    ) -> Result<(), PluginLifecycleError> {
        Ok(())
    }

    // Existing protocol-based domain contract:
    fn buildProtocol(&mut self, function: &str, params: &str) -> Protocol;
    fn domainSetup(&mut self, path: Option<&str>, protocol: &Protocol);
    fn getDomain(&mut self) -> &mut dyn IDomain;
}
```

### 7.2 Manifest and catalog

```rust
pub struct PluginManifest {
    pub contract_version: u32,
    pub name: String,
    pub version: String,
    pub kind: PluginKind,
    pub endpoints: Vec<PluginEndpointDescriptor>,
}
```

The catalog rejects, among other things:

- incompatible contract versions,
- empty or invalid plugin and endpoint names,
- duplicate plugin names,
- duplicate HTTP method and normalized path pairs,
- reserved static routes,
- query strings, fragments, dynamic segments, and traversal segments in plugin paths,
- invalid media types,
- unbounded request bodies,
- request bodies on `GET` and `DELETE`.

### 7.3 Query parameters in contract version 7

Dynamic Rocket routes have no typed handler signature such as `query: Option<String>`. The plugin therefore has to declare query parameters explicitly:

```rust
pub struct PluginQueryParameterDescriptor {
    pub name: String,
    pub required: bool,
    pub description: Option<String>,
    pub example: Option<String>,
    pub multiline: bool,
}

pub struct PluginEndpointDescriptor {
    // ...
    pub query_parameters: Vec<PluginQueryParameterDescriptor>,
    // ...
}
```

This metadata is part of the current contract version 8 and is serialized into each plugin manifest. `PluginRouteFactory` turns it into real OpenAPI `Parameter` entries; the generic Rocket handler continues to read the raw request URI at runtime. The host and every dynamic library must use contract version 8 and export/load `InstantiateV2`.

### 7.4 Request-body examples for dynamic POST endpoints

Static `Json<T>` handlers derive their request schema from Rust types. Dynamic handlers have no typed Rocket signature, so a plugin declares its request-body documentation and concrete Swagger example in the manifest:

```rust
pub struct PluginRequestBodyDescriptor {
    pub description: Option<String>,
    pub example: Option<serde_json::Value>,
}

pub struct PluginEndpointDescriptor {
    // ...
    pub request_body: Option<PluginRequestBodyDescriptor>,
    // ...
}
```

A JSON endpoint can attach the metadata with the builder API:

```rust
post(
    "Variant filtering",
    "load-snv-data",
    "/loadSnvData",
    "Loads SNV data into the session-related plugin cache",
    None,
)
.request_body_description(
    "One or more unique patient UUIDs to load",
)
.request_body_example(serde_json::json!({
    "patient_ids": [
        "00000000-0000-0000-0000-000000000001"
    ]
}));
```

`PluginRouteFactory` writes the value to `requestBody.content[media-type].example`. Swagger UI then displays the same structured example and uses it to prefill **Try it out**. The example is documentation only; the plugin handler remains responsible for deserializing and validating the body. Catalog validation rejects null examples, examples without a finite body contract, and serialized examples larger than 128 KiB.

Because `request_body` changes the shared descriptor layout, this feature is part of contract version 8 and requires the matching `InstantiateV2` host/plugin rebuild.

### 7.5 Session lifecycle callbacks

Session-scoped plugin state is released through a generic lifecycle callback instead of a plugin-specific helper in `UserApi`:

```rust
pub struct PluginSessionContext {
    pub session_id: String,
}

fn on_session_closed(
    &mut self,
    context: &PluginSessionContext,
) -> Result<(), PluginLifecycleError>;
```

The static API remains the only component that can read the raw `sid_token`. `UserApi::ApiHelper::SessionContext` hashes that token into the same opaque identifier exposed through `PluginPrincipal.session_id`, then calls `plugin_host.notify_session_closed(&context)`. The explicitly owned `PluginHostInstance` notifies every plugin loaded in that host while collecting errors independently. Plugins without session-scoped state use the default no-op implementation. `VariantFilter` overrides the callback and removes its own SNV dataset, active load ticket, and generation counter from `shared_snv_cache()`.

```mermaid
sequenceDiagram
    participant AM as AuthenticateManager
    participant SC as SessionContext
    participant Host as PluginHostInstance
    participant VF as VariantFilter
    participant Cache as SNV cache

    AM->>AM: Remove or expire sid_token session
    AM->>SC: notify_plugins_session_closed(raw token)
    SC->>SC: SHA-256 + URL-safe Base64
    SC->>Host: notify_session_closed(opaque session ID)
    Host->>VF: IPlugin::on_session_closed(context)
    VF->>Cache: clear(context.session_id)
```

Notification is best-effort: a plugin error or panic is reported and logged, but it cannot keep an expired or explicitly removed backend session alive. The callback itself was introduced with contract version 4; the request-body descriptor extension was introduced with contract version 5. The binary ABI is version 2; the logical plugin contract remains version 8. The host-services logging bridge is part of ABI v2 and is exchanged through C-compatible pointers/slices.

## 8. OpenAPI and Swagger pipeline

```mermaid
flowchart LR
    StaticRoutes["openapi_get_routes_spec!\nstatic Rocket routes"]
    StaticSpec["static OpenAPI"]
    StaticMeta["extend_static_openapi\nsummary and description"]
    PluginCatalog["PluginCatalog"]
    PluginSpec["PluginRouteFactory::extend_openapi"]
    QueryMeta["query parameters + multiline"]
    BodyExamples["dynamic POST request examples"]
    FinalSpec["merged OpenAPI"]
    JsonRoute["get_openapi_route\n/openapi.json"]
    Swagger["Swagger UI"]

    StaticRoutes --> StaticSpec
    StaticSpec --> StaticMeta
    StaticMeta --> PluginSpec
    PluginCatalog --> PluginSpec
    PluginSpec --> QueryMeta
    QueryMeta --> BodyExamples
    BodyExamples --> FinalSpec
    FinalSpec --> JsonRoute
    JsonRoute --> Swagger
```

### Important rules

- Exactly **one** OpenAPI document is published.
- `openapi_get_routes_spec!` returns static routes and a mutable `OpenApi` object.
- Plugin operations are inserted directly into `spec.paths` with typed Okapi structures.
- Dynamic POST examples are copied from `PluginRequestBodyDescriptor.example` into the request media type.
- The complete document must not be serialized to `serde_json::Value` and deserialized back; flattened Okapi maps can then produce duplicate response keys.
- `get_openapi_route()` is called only after all extensions are complete.
- `openapi_spec.servers` contains the normalized `baseUrlExtension` path.

### Multiline query input

The project marks string query parameters named `query` as:

```yaml
type: string
format: multiline
```

`swagger-initializer.js` registers the `JsonSchema_string_multiline` component, and `swagger-index.css` renders it as a wide, vertically resizable `textarea`.

For dynamic routes, the OpenAPI operation must first contain a real entry under `Operation.parameters`. A summary or description alone does not create an input field in Swagger UI.

When replacing embedded Swagger assets, the `/index.css` and `/swagger-initializer.js` routes returned by `make_swagger_ui()` are removed from the route vector and replaced by project-specific routes. This avoids Rocket route collisions.

## 9. Creating a static endpoint

An endpoint is static when it belongs to the platform or login/session handling. Patient master-data endpoints belong to the dynamic `PatientMaster` domain plugin.

### Step 1: Define request and response models

Use serializable and schematizable models for JSON bodies:

```rust
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ExampleRequest {
    pub value: String,
}
```

For multiple query fields, prefer a dedicated `FromForm` type:

```rust
#[derive(Debug, rocket::form::FromForm, schemars::JsonSchema)]
pub struct ExampleQuery {
    /// Serialized domain filter parameters.
    pub query: Option<String>,
}
```

### Step 2: Move domain logic out of the Rocket handler

The route should handle only transport, authentication, and type conversion. Small transport helpers can remain private in `StaticApi`; reusable application and domain logic belongs in the appropriate `UseCases` application service or domain layer.

### Step 3: Define the route in `StaticApi/mod.rs`

```rust
/// # Load example data
///
/// Returns example data using an optional filter.
#[function_name::named]
#[openapi(
    tag = "Core data",
    operation_id = "getExample"
)]
#[get("/getExample?<query>")]
pub fn getExample(
    token: Result<AuthorizeToken<'_>, NetworkResponse>,
    query: Option<String>,
) -> Result<Json<Option<ExampleResponse>>, NetworkResponse> {
    let user_id = authenticated_user_id(token.as_ref(), function_name!())?;
    handlers::get_example(&user_id, query)
}
```

The Rustdoc heading becomes the operation summary in `rocket_okapi`. `operation_id` is a unique technical identifier and is shown in Swagger UI only when `display_operation_id` is enabled.

### Step 4: Register the route

The function must be included in `prepareRocketRoutes()`:

```rust
let (mut endpoints, mut openapi_spec) =
    openapi_get_routes_spec![settings:
        StaticApi::getLoginUrl,
        StaticApi::persistLogFromUi,
        StaticApi::getExample
    ];
```

Without this entry, the route is neither mounted nor included in the static OpenAPI document.

### Step 5: Add the parameter description

For a primitive `Option<String>`, the description can be added centrally:

```rust
fn set_query_parameter_description(
    spec: &mut OpenApi,
    path: &str,
    parameter_name: &str,
    description: &str,
) -> Result<(), String> {
    let operation = spec.paths
        .get_mut(path)
        .and_then(|item| item.get.as_mut())
        .ok_or_else(|| format!("GET {path} is missing"))?;

    let parameter = operation.parameters
        .iter_mut()
        .find_map(|entry| match entry {
            RefOr::Object(parameter)
                if parameter.location.eq_ignore_ascii_case("query")
                    && parameter.name == parameter_name => Some(parameter),
            _ => None,
        })
        .ok_or_else(|| {
            format!("Query parameter '{parameter_name}' is missing on GET {path}")
        })?;

    parameter.description = Some(description.to_owned());
    Ok(())
}
```

Call it after `openapi_get_routes_spec!` and before `get_openapi_route()`:

```rust
set_query_parameter_description(
    &mut openapi_spec,
    "/getExample",
    "query",
    "Serialized filter and paging parameters.",
)?;
```

### Step 6: Apply the multiline format

```rust
mark_query_parameters_as_multiline(
    &mut openapi_spec,
    "query",
)?;
```

The function can only mark query parameters that already exist.

### Step 7: Maintain security and configuration lists

- Classify the path in the Keycloak/UMA authorization configuration.
- Add the path to `is_reserved_route()` when plugins must never override it.
- Verify CORS requirements and allowed HTTP methods.
- Do not pass login or session material into downstream domain logic.

### Step 8: Add tests

At minimum, verify that:

- the route is reachable through Rocket's local client,
- the handler is never executed without a session,
- `openapi.json` contains path, method, summary, query description, and schema,
- invalid query values return the expected status,
- no plugin can override the path.

## 10. Creating a dynamic plugin endpoint

An endpoint is dynamic when its complete domain meaning belongs to a plugin and removing the plugin is allowed to remove the endpoint as well.

### Step 1: Extend the plugin manifest

Example GET endpoint with an outer `query` parameter under contract v3:

```rust
use PluginContracts::ApiContract::{
    PluginEndpointDescriptor,
    PluginQueryParameterDescriptor,
};

let endpoint = PluginEndpointDescriptor::get(
    "get-example",
    "/getExample",
)
.query_parameter(
    PluginQueryParameterDescriptor::required("query")
        .documented("Query: id={exampleId}[&includeDetails=true]")
        .example("id=EXAMPLE_ID&includeDetails=true")
        .multiline(),
)
.documented(
    "Example plugin",
    "Returns one example",
    Some("Loads the example through the plugin domain."),
);
```

POST example:

```rust
let endpoint = PluginEndpointDescriptor::post(
    "persist-example",
    "/persistExample",
)
.json_body(2 * 1024 * 1024)
.documented(
    "Example plugin",
    "Persists an example",
    None::<String>,
);
```

### Step 2: Add the endpoint to the plugin manifest

```rust
pub(crate) fn manifest() -> PluginManifest {
    let mut manifest = PluginManifest::new(
        "ExamplePlugin",
        env!("CARGO_PKG_VERSION"),
        PluginKind::Domain,
    );

    manifest.endpoints = vec![endpoint];
    manifest
}
```

Endpoint ownership is resolved directly from the manifest HTTP contract; no function-ownership mapping is maintained.

### Step 3: Extend the dispatcher

```rust
pub(crate) fn handle(
    plugin: &mut ExamplePlugin,
    request: PluginEndpointRequest,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    match request.endpoint_id.as_str() {
        "get-example" => get_example(plugin, &request),
        "persist-example" => persist_example(plugin, &request),
        _ => Err(PluginEndpointError::not_supported(&request.endpoint_id)),
    }
}
```

### Step 4: Validate query and body inside the plugin

The generic Rocket handler passes the raw query string in `raw_query`. The current API convention uses an outer parameter named `query`, whose value is itself a domain query:

```text
?query=id%3DEXAMPLE_ID%26includeDetails%3Dtrue
```

The plugin decodes the outer value and validates every required domain field. For JSON:

```rust
let input: ExampleRequest = serde_json::from_slice(&request.body)
    .map_err(|error| {
        PluginEndpointError::bad_request(
            "invalid_example_request",
            "The example request is invalid",
            error.to_string(),
        )
    })?;
```

### Step 5: Execute the domain operation

The handler can reuse the protocol-based domain path:

```text
buildProtocol(function, params)
        ↓
domainSetup(path, protocol)
        ↓
getDomain().apply(user_id)
```

Use `request.principal.user_id` as the user identifier. Session-scoped plugins may use `request.principal.session_id` as an opaque cache key.

### Step 6: Create a framework-neutral response

```rust
PluginEndpointResponse::json(200, &result)
```

or fail with a structured error:

```rust
Err(PluginEndpointError::not_found(
    "example_not_found",
    "No example was found",
    "No data exists for the requested identifier",
))
```

The plugin uses no Rocket types. `UserApi` converts the response and validates status, Content-Type, and allowed headers.

### Step 7: Connect `IPlugin`

```rust
fn manifest(&self) -> PluginManifest {
    Api::manifest()
}

fn handle_endpoint(
    &self,
    request: PluginEndpointRequest,
    cancellation: &PluginCancellation,
) -> Result<PluginEndpointResponse, PluginEndpointError> {
    Api::handle(self, request)
}
```

Keep the constructor side-effect free:

```rust
pub fn CreatePlugin() -> Box<dyn IPlugin> {
    Box::new(ExamplePlugin::new())
}

declare_plugin!(CreatePlugin);
```

### Step 8: Update ABI and build when necessary

The current ABI pair is logical contract version `7` plus ABI-v2 constructor `InstantiateV2`. When the plugin contract changes structurally:

1. Increase `PLUGIN_CONTRACT_VERSION`.
2. Increase the constructor symbol to the matching next version, for example `InstantiateV7`.
3. Update `declare_plugin!` and the loader to use the same symbol.
4. Rebuild the host and all plugins with the same workspace, toolchain, and dependency graph.
5. Remove old libraries from deployment and plugin directories.

### Step 9: Update plugin documentation and tests

Document in the plugin's `README.md` and `README_DE.md`:

- method and path,
- query parameters,
- request and response format,
- authentication requirement,
- domain dependencies,
- error codes,
- body limit and concurrency behavior.

## 11. Query-parameter convention

Many GET routes use a **nested** parameter:

```text
outer HTTP query:  query=<encoded value>
inner value:       table=patients&filter=...
```

Example:

```bash
curl --get "$BASE_URL/getProcessById" \
  --data-urlencode 'query=template=false&pid=PROCESS_VALUE_ID' \
  --cookie cookies.txt
```

Swagger UI encodes the complete value of the outer field. Otherwise, an unencoded inner `&` can be interpreted as a second outer parameter by a client or reverse proxy.

### Required versus optional

- Static route: `String` or a non-optional `FromForm` field produces `required: true`; `Option<String>` produces `required: false`.
- Dynamic route: `PluginQueryParameterDescriptor::required("query")` or `optional("query")` sets the value explicitly.

## 12. Security boundary

### Centralized in `UserApi`

- OIDC Authorization Code Flow,
- Keycloak and LDAP/ADFS identity brokered through Keycloak,
- JWKS and JWT validation,
- session refresh,
- group validation,
- Keycloak UMA authorization,
- CORS,
- OpenAPI and Swagger publication.

### Before the plugin call

`PluginEndpointHandler` validates:

1. `AuthorizeToken`,
2. expected request Content-Type,
3. configured body limit,
4. body read and size overflow,
5. creation of the sanitized `PluginPrincipal`.

### After the plugin call

`UserApi` validates:

- HTTP status is in the accepted range,
- response Content-Type matches `produces`,
- header values contain no CR/LF characters,
- only allowlisted headers are copied,
- redirects target safe local paths only.

### Authorization configuration

A dynamic path is not authorized merely because it appears in a manifest. Central authorization configuration remains authoritative. In the current model, `WhiteList` means that UMA is skipped after successful authentication; it does not automatically mean “public.”

## 13. Known limits and technical debt

- Rocket routes are built at startup. A plugin loaded later cannot add a route to an already launched Rocket instance without a process restart.
- Plugin paths are currently static; `<path_parameter>` is intentionally rejected.
- Dynamic routes depend on a freshly built and staged plugin library. The current workspace and `make.sh` include `VariantFilter`; stale libraries in deployment directories must still be removed during an ABI upgrade.
- Rust trait objects across a dynamic-library boundary are not a long-term stable ABI. The host and plugins must be built together.
- `PluginHostInstance::handle_endpoint()` does not hold the host-local manager lock during plugin execution. After catalog resolution by HTTP method and REST path, the concrete plugin runtime is synchronized by its own plugin-specific `Mutex`. The global lock is therefore released before domain execution begins.
- logical contract version 8 and ABI-v2 constructor `InstantiateV2` must be deployed together; any later ABI change requires the next matching pair.
- `openapi_content()` must not mark request and response bodies globally as `format: multiline`. The multiline format belongs only on query parameters that explicitly declare it.
- Dynamic POST examples document representative payloads, but the current host still publishes a generic request-body schema. Keep the manifest example synchronized with the actual deserialization type and retain a deserialization test whenever that type changes.
- Authorization lists must be reviewed for every new static or dynamic endpoint.

## 14. Test strategy

### Static API

```text
StaticApi handler
  + request-guard test
  + query validation
  + handler/use-case test
  + OpenAPI path and parameter
  + Rocket local client
```

### Dynamic API

```text
PluginManifest
  + PluginCatalog validation
  + Rocket route construction
  + OpenAPI operation and query parameter
  + handler dispatch
  + body/Content-Type limits
  + response hardening
  + real dynamic-library integration
```

Recommended commands:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked --all-targets
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
```

Inspect OpenAPI:

```bash
curl -fsS "$BASE_URL/openapi.json" -o /tmp/ezf-openapi.json
jq '.paths | keys' /tmp/ezf-openapi.json
jq '.paths["/getProcessById"].get.parameters' /tmp/ezf-openapi.json
```

Detect duplicate JSON keys:

```bash
python3 - /tmp/ezf-openapi.json <<'PY'
import json
import sys


def reject_duplicates(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"Duplicate JSON key: {key}")
        result[key] = value
    return result

with open(sys.argv[1], encoding="utf-8") as source:
    document = json.load(source, object_pairs_hook=reject_duplicates)

print(document["openapi"])
print(len(document.get("paths", {})))
PY
```

## 15. Checklists

### New static endpoint

- [ ] Ownership is platform, login/session, or static core data.
- [ ] Request and response models are defined.
- [ ] Domain logic is separated from the Rocket handler.
- [ ] `AuthorizeToken` or the appropriate static guard is present.
- [ ] The route is registered in `openapi_get_routes_spec!`.
- [ ] Summary, description, operation ID, and query description are present.
- [ ] The path is reserved against plugins when required.
- [ ] Authorization configuration is updated.
- [ ] OpenAPI and integration tests exist.

### New dynamic endpoint

- [ ] Ownership clearly belongs to the plugin.
- [ ] Endpoint ID is unique within the plugin.
- [ ] `(method, path)` does not collide with static or other plugin routes.
- [ ] Query parameters are explicitly declared in the manifest.
- [ ] Body Content-Type and a finite size limit are declared.
- [ ] `handle()` dispatches the endpoint ID.
- [ ] The handler validates query/body and returns structured errors.
- [ ] The plugin uses no Rocket or `UserApi` types.
- [ ] The plugin README is updated in English and German.
- [ ] ABI version and constructor symbol match the host.
- [ ] Catalog, OpenAPI, handler, and library-integration tests pass.

## 16. Relevant files

| File                                                                                                | Role                                                           |
| --------------------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| [`UserApi/src/ApiHelper/ApiStartUp.rs`](../UserApi/src/ApiHelper/ApiStartUp.rs)                     | Startup, static and dynamic routes, OpenAPI, Swagger           |
| [`UserApi/src/RestApi/StaticApi/mod.rs`](../UserApi/src/RestApi/StaticApi/mod.rs)                   | Static Rocket routes and Swagger assets                        |
| [`UserApi/src/RestApi/DynamicApi/mod.rs`](../UserApi/src/RestApi/DynamicApi/mod.rs)                 | Dynamic Rocket adapter, request handler, and OpenAPI extension |
| [`UserApi/src/RestApi/query.rs`](../UserApi/src/RestApi/query.rs)                                   | Static query metadata and OpenAPI multiline marking            |
| [`UserApi/swagger_assets/swagger-index.css`](../UserApi/swagger_assets/swagger-index.css)           | Query-input layout                                             |
| [`UserApi/swagger_assets/swagger-initializer.js`](../UserApi/swagger_assets/swagger-initializer.js) | Swagger textarea component                                     |
| [`PluginContracts/src/ApiContract.rs`](../PluginContracts/src/ApiContract.rs)                       | Manifest, endpoint, request, response, and catalog types       |
| [`PluginContracts/src/IPlugin.rs`](../PluginContracts/src/IPlugin.rs)                               | Plugin trait and exported constructor                          |
| [`PluginHost/src/PluginManager/mod.rs`](../PluginHost/src/PluginManager/mod.rs)                     | Library and plugin lifecycle                                   |
| [`PluginHost/src/PluginHostInstance/mod.rs`](../PluginHost/src/PluginHostInstance/mod.rs)            | Explicit runtime instance and dispatch                                    |
| [`Plugins/ProcessTracker/src/Api/mod.rs`](../Plugins/ProcessTracker/src/Api/mod.rs)                 | ProcessTracker manifest and handlers                           |
| [`Plugins/VariantFilter/src/Api/mod.rs`](../Plugins/VariantFilter/src/Api/mod.rs)                   | VariantFilter manifest and handlers                            |

## 17. Summary

The architecture cleanly separates the HTTP platform from domain plugins:

```text
Static:
Rocket + login + Keycloak/LDAP + session + UMA + CORS
+ OpenAPI/Swagger + platform endpoints

Dynamic:
plugin manifest + domain endpoints
+ query/body validation + domain execution
```

A static endpoint is implemented as a typed Rocket handler and added to `openapi_get_routes_spec!`. A dynamic endpoint is described in the plugin manifest, processed by `IPlugin::handle_endpoint()`, and integrated into Rocket and OpenAPI by `PluginRouteFactory` during startup. In both cases, the complete security boundary remains inside `UserApi`.

### VariantFilter: bounded session caches

`VariantFilter` uses bounded in-memory caches only. The SNV cache defaults to a 30-minute idle TTL, 16 sessions, and 256 MiB estimated resident memory. The short-lived filtered-result cache defaults to 10 minutes, 16 sessions, and 128 MiB. Runtime overrides use `VARIANT_FILTER_*_CACHE_*` environment variables. The memory ceiling uses a conservative serialized-payload estimate with a safety factor and management overhead.
