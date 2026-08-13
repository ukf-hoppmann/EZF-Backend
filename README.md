# EZF-Backend

[Deutsche Dokumentation](README_DE.md)

`EZF-Backend` is a modular Rust backend for patient, process, form, and view data. It combines a Rocket REST API, OIDC login through Keycloak, optional identity derivation from a Keycloak-brokered LDAP/ADFS boundary token, server-side sessions, Keycloak UMA authorization, administrative import/export commands, and dynamically loaded domain and database plugins.

This documentation describes the uploaded project state at workspace version **3.0.14** and Rust edition **2024**.

> [!CAUTION]
> **Do not deploy the uploaded archive unchanged.** It contains environment-specific configuration, a generated Rocket secret file, database configuration files, helper files for registry access, log files, and Git metadata. Treat every credential that has ever been stored in the archive or its history as exposed: rotate it, remove it from the repository and image context, and inject it through a protected runtime secret mechanism.

## Contents

- [Overview](#overview)
- [Architecture](#architecture)
- [Project structure](#project-structure)
- [Requirements](#requirements)
- [Quick start](#quick-start)
- [Runtime configuration](#runtime-configuration)
- [Login, Keycloak, and LDAP/ADFS](#login-keycloak-and-ldapadfs)
- [Authentication sessions and token refresh](#authentication-sessions-and-token-refresh)
- [Authorization with Keycloak UMA](#authorization-with-keycloak-uma)
- [REST API](#rest-api)
- [Administrative CLI](#administrative-cli)
- [Build and deployment](#build-and-deployment)
- [Plugin system](#plugin-system)
- [Docker, CI, and reverse proxy](#docker-ci-and-reverse-proxy)
- [Testing](#testing)
- [Security and known limitations](#security-and-known-limitations)
- [Troubleshooting](#troubleshooting)
- [License](#license)

## Overview

### Main capabilities

- Rocket `0.5.1` HTTP API with optional OpenAPI/Swagger UI
- `login_required` and `no_login_required` build modes
- OIDC Authorization Code flow through Keycloak
- optional Keycloak identity-provider hint through `kc_idp_hint`
- three identity-source modes: direct Keycloak, brokered LDAP/ADFS boundary, and automatic fallback
- RS256 signature verification against OIDC discovery metadata and JWKS public keys
- opaque browser session cookie with server-side token storage and refresh handling
- authenticated group checks and fine-grained Keycloak UMA authorization
- patient, process, form, recursive-form, field-extension, and view operations
- session-scoped SNV loading and diagnostic cache access through the `VariantFilter` plugin
- JSON import/export and database connection testing from the command line
- dynamically loaded domain and database plugins for Linux, macOS, and Windows library formats
- Microsoft SQL Server, MySQL/MariaDB, ODBC, and embedded ORM components

### Reviewed project state

| Property                             | Current value                              |
| ------------------------------------ | ------------------------------------------ |
| Workspace version                    | `3.0.14`                                   |
| Rust edition                         | `2024`                                     |
| Executable crate                     | `BackendSrv`                               |
| HTTP framework                       | Rocket `0.5.1`                             |
| Default listener                     | `0.0.0.0:8081`                             |
| Current `baseUrlExtension` templates | `/`                                        |
| Default login feature                | `login_required`                           |
| `BackendSrv` API feature             | `swagger`                                  |
| Main database profile                | `db_mssql`                                 |
| Main mapped domain plugin            | `ProcessTracker`                           |
| Optional mapped domain plugin        | `VariantFilter` in dev/prod/test templates |
| Session cookie name                  | `sid_token`                                |

The build scripts edit Cargo manifests before compiling. The effective feature selection can therefore differ from the values shown in the checked-in manifests.

## Architecture

### Component overview

```mermaid
flowchart LR
    Browser[Browser / frontend]
    Client[API client]
    Operator[Operator / CLI]

    subgraph Backend[BackendSrv process]
        Entry[BackendSrv\nstartup and CLI]
        Rocket[UserApi\nRocket routes and CORS]
        Auth[OIDC authentication\nsessions and UMA guards]
        Calls[ApiCalls and handlers]
        UC[UseCases\nprotocols and PatientManager]
        PM[PluginManager\nlibloading]
        Infra[Infrastructure\nconfiguration and data sources]
        Model[Entities\nDTOs and repositories]
        Shared[Common\nlogging, HTTP and DB helpers]
    end

    subgraph Identity[Identity and authorization]
        KC[Keycloak]
        External[LDAP / ADFS / external IdP\nbehind Keycloak]
        JWKS[OIDC discovery and JWKS]
    end

    subgraph DomainPlugins[Domain plugins]
        PT[ProcessTracker]
        VF[VariantFilter]
        Panels[Panels]
        SnvCache[(Session-scoped\nSNV cache)]
    end

    subgraph DatabasePlugins[Database plugins]
        Molgen[MolgenDB\nMS SQL Server]
        Onkostar[Onkostar\nMySQL]
    end

    MSSQL[(Microsoft SQL Server)]
    MYSQL[(MySQL / MariaDB)]

    Browser --> Rocket
    Client --> Rocket
    Operator --> Entry
    Entry --> Rocket
    Rocket --> Auth
    Auth <--> KC
    KC <--> External
    Auth --> JWKS
    Rocket --> Calls
    Calls --> UC
    Calls --> Infra
    UC --> PM
    PM --> PT
    PM --> VF
    PM --> Panels
    PT --> Molgen
    VF --> Molgen
    VF --> SnvCache
    PM -. available database plugin .-> Onkostar
    Molgen --> MSSQL
    Onkostar --> MYSQL
    Infra --> Model
    UC --> Model
    Shared --> Rocket
    Shared --> UC
    Shared --> Infra
```

### Workspace responsibilities

| Crate or directory                                                 | Responsibility                                                                                                     |
| ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `BackendSrv`                                                       | executable entry point, CLI parsing, CLI secret authorization, startup, import/export, connection test, API launch |
| `UserApi`                                                          | Rocket routes, request guards, OIDC, sessions, Keycloak UMA authorization, CORS, responses, OpenAPI                |
| `UseCases`                                                         | protocols, `PatientManager`, plugin interfaces, dynamic plugin manager, operation dispatch                         |
| `Infrastructure`                                                   | main-configuration loading, data-source creation, concrete operation wiring                                        |
| `Entities`                                                         | domain models, DTOs, repository objects, configuration schema, persistence wrappers, errors                        |
| `Common`                                                           | logging, HTTP helpers, paths, database abstractions, ODBC/MSSQL/MySQL support                                      |
| [`Plugins/ProcessTracker`](Plugins/ProcessTracker/README.md)       | primary domain router for process, form, view, persistence, import, and export operations                          |
| [`Plugins/VariantFilter`](Plugins/VariantFilter/README.md)         | SNV loading, validation, variant derivation, and session-scoped in-memory cache                                    |
| [`Plugins/Panels`](Plugins/Panels/README.md)                       | generic domain-operation wrapper; built and staged but not currently mapped                                        |
| [`Plugins/Database/MolgenDB`](Plugins/Database/MolgenDB/README.md) | Microsoft SQL Server database plugin used by ProcessTracker and VariantFilter                                      |
| [`Plugins/Database/Onkostar`](Plugins/Database/Onkostar/README.md) | MySQL-backed patient-identifier source; available but not selected by current ProcessTracker builders              |
| `welds*`                                                           | embedded/adapted ORM and database connection crates                                                                |
| `odbc-rs`                                                          | embedded ODBC wrapper                                                                                              |

All five plugin crates are workspace members. Runtime activation is nevertheless controlled separately by the staged library files and the selected configuration's `function_modules` entries. `VariantFilter` is mapped by `config_dev.json`, `config_prod.json`, and `config_test.json`, but not by `config.json`, `config_dev_swagger.json`, or the checked-in `deployment/config.json`.

> [!NOTE]
> `VariantFilter` currently declares package version `3.0.13`, while the workspace and the other plugin packages are at `3.0.14`. Align this before the next coordinated release.

### Domain request flow

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant R as Rocket route
    participant G as Authentication / authorization guards
    participant H as Handler / ApiCalls
    participant U as UseCases
    participant P as Domain plugin
    participant D as Database plugin
    participant DB as Database

    C->>R: GET or POST with sid_token cookie
    R->>G: Route, method, path, query
    G->>G: Validate session, JWTs, groups, and permission
    G->>H: Authenticated user and validated input
    H->>U: Build and execute protocol
    U->>P: Resolve function_modules mapping
    P->>D: Build database protocol
    D->>DB: Query or persistence
    DB-->>D: Result
    D-->>P: Repository / response
    P-->>H: OperationResponse or ErrorData
    H-->>C: JSON and HTTP status
```

### Runtime layout

The service resolves paths from `EZFBACKEND_HOME`. The main configuration is loaded from `deployment/config.json`; plugins are selected by build profile and activated through `function_modules`.

```text
$EZFBACKEND_HOME/
├── Rocket.toml
├── deployment/
│   ├── config.json
│   ├── debug/
│   │   └── plugins/
│   │       ├── libProcessTracker.<ext>
│   │       ├── libVariantFilter.<ext>
│   │       ├── libPanels.<ext>
│   │       └── database/
│   │           ├── MolgenDB/
│   │           │   ├── libMolgenDB.<ext>
│   │           │   ├── config.json
│   │           │   └── database.ini
│   │           └── Onkostar/
│   │               ├── libOnkostar.<ext>
│   │               ├── config.json
│   │               └── database.ini
│   └── release/
│       └── plugins/                  # same structure for release
└── .secrets/
    └── rocket.secret-key             # runtime secret; never commit or archive
```

Each plugin directory contains its own English `README.md` and German `README_DE.md` with configuration, functions, build commands, tests, and plugin-specific limitations.

## Project structure

```text
EZF-Backend/
├── BackendSrv/                 # executable and administrative CLI
├── UserApi/                    # Rocket API, auth guards, CORS, OpenAPI
├── UseCases/                   # protocols, patient manager, plugin system
├── Infrastructure/            # configuration and data sources
├── Entities/                  # models, repositories, configuration schema
├── Common/                    # shared networking, logging, and database code
├── Plugins/
│   ├── ProcessTracker/        # domain router; README.md + README_DE.md
│   ├── VariantFilter/         # SNV domain/cache; README.md + README_DE.md
│   ├── Panels/                # generic domain wrapper; README.md + README_DE.md
│   └── Database/
│       ├── MolgenDB/          # MS SQL Server; README.md + README_DE.md
│       └── Onkostar/          # MySQL; README.md + README_DE.md
├── Config/                    # environment-specific main-config templates
├── Docker/                    # current development/test/production Dockerfiles
├── Queries/                   # SQL maintenance and analysis scripts
├── TestData/                  # sample data
├── docs/                      # diagrams, examples, test cases, Keycloak notes
├── welds*/                    # ORM components
├── odbc-rs/                   # ODBC component
├── 02-ezf-backend.sh          # secret-aware command wrapper
├── run_make.sh                # release build and staging
├── run_make_dev.sh            # debug and release build and staging
├── set_enviro.sh              # manifest and environment mutation
└── make.sh                    # deployment artifact staging
```

## Requirements

- Rust toolchain with Rust 2024 edition support and Cargo
- C/C++ build tools, linker, `pkg-config`, and `libclang` as required by dependencies
- ODBC runtime/development libraries and the appropriate SQL Server driver for MolgenDB
- MySQL/MariaDB client/development libraries when building or using Onkostar
- access to the configured databases for integration tests and operation
- Keycloak for `login_required` builds
- an OIDC-capable upstream provider when using the LDAP/ADFS boundary mode
- OpenSSL CLI for `02-ezf-backend.sh init`
- optionally Docker, Caddy, tmux, and GitHub Container Registry access

For Linux, the staging scripts normally use `EZFBACKEND_SHAREDLIBS=so`; for macOS use `dylib`. The shell staging workflow does not provide a complete Windows path.

## Quick start

### 1. Set the project environment

```bash
export EZFBACKEND_HOME="$PWD"
export EZFBACKEND_SHAREDLIBS=so       # dylib on macOS
export EZFBACKEND_DOCKERIZED=0
export EZFBACKEND_SWAGGERUI=1
export EZFBACKEND_LOGIN_REQUIRED=1
```

### 2. Select and sanitize a configuration

```bash
cp Config/config_dev_swagger.json Config/config.json
```

Replace all environment-specific URLs and secret values. Do not commit `Config/config.json` or database `database.ini` files.

### 3. Create the Rocket secret

```bash
chmod 700 02-ezf-backend.sh
./02-ezf-backend.sh init
./02-ezf-backend.sh status
```

The wrapper creates `.secrets/rocket.secret-key` with restrictive permissions and supplies the same value as `ROCKET_SECRET_KEY` and as the credential for protected CLI commands.

### 4. Build and stage

Development plus release:

```bash
./run_make_dev.sh
```

Release only:

```bash
./run_make.sh
```

> [!WARNING]
> `set_enviro.sh`, invoked by both scripts, modifies Cargo manifests with `sed` and creates `.bak` files. Review `git diff` after every build. `run_make.sh` hard-codes `login_required`; only `run_make_dev.sh` currently evaluates `EZFBACKEND_LOGIN_REQUIRED=0`.

### 5. Start the server

```bash
./02-ezf-backend.sh server
```

The wrapper searches, in order, for an explicit `EZFBACKEND_BINARY`, `deployment/release/run.sh`, `target/release/BackendSrv`, or a root-level `BackendSrv` binary. The current `run_backend` implementation does **not** execute the Cargo fallback displayed by `status`; ensure an executable binary exists.

With the current root API prefix, a basic direct-HTTP check is:

```bash
curl --fail http://127.0.0.1:8081/version
```

Rocket does not enable TLS in the supplied `Rocket.toml`; production TLS is expected at a correctly configured reverse proxy or through explicit Rocket TLS settings.

## Runtime configuration

### Configuration files

The project contains these main templates:

```text
Config/config.json
Config/config_dev.json
Config/config_dev_swagger.json
Config/config_prod.json
Config/config_test.json
```

`make.sh` copies `Config/config.json` to `deployment/config.json`. Startup itself looks for `deployment/config.json` below `EZFBACKEND_HOME`; `deploymentlocation` is available only after that initial configuration has been loaded.

### General fields

| Field                 | Meaning                                                                 |
| --------------------- | ----------------------------------------------------------------------- |
| `function_modules`    | maps application operations to domain plugin names                      |
| `authorization_lists` | classifies endpoint paths for authentication/UMA behavior               |
| `allowedOrigins`      | exact CORS origin allowlist; credentials are enabled                    |
| `servicelocation`     | binary location used by version-related logic                           |
| `deploymentlocation`  | deployment path used by OIDC HTTP helpers and runtime operations        |
| `loglevel`            | application log level                                                   |
| `domain`              | optional cookie domain                                                  |
| `secureCookie`        | sets the `Secure` flag on session/state cookies                         |
| `httpOnlyCookie`      | sets the `HttpOnly` flag on the session cookie                          |
| `cookieExpireSeconds` | server-session and browser-cookie lifetime                              |
| `baseUrlExtension`    | mount prefix for domain routes and Swagger; current templates use `/`   |
| `systemuser`          | identity used in `no_login_required` mode and administrative operations |

### Authentication fields

| Field                         | Meaning and operational notes                                                                                                                                         |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `preferredidp`                | optional Keycloak identity-provider alias. When present, `/login` sends it as `kc_idp_hint`; `null` or omitted lets Keycloak show its normal login/provider selection |
| `oiidentitysource`            | identity mode: recommended values are `keycloak`, `ldap`, or `auto`                                                                                                   |
| `oiallowinsecuretls`          | disables certificate verification for OIDC calls when true; development only                                                                                          |
| `oiuserkeys`                  | semicolon-separated claim mapping: ID; primary username; fallback username; given name; family name                                                                   |
| `oiusergroupkeys`             | group claim name followed by allowed groups, separated by semicolons                                                                                                  |
| `oildapconfigurationendpoint` | OIDC discovery URL used to validate the broker/boundary identity token                                                                                                |
| `oikeycloakbase`              | Keycloak base URL                                                                                                                                                     |
| `oirealm`                     | Keycloak realm                                                                                                                                                        |
| `oiclientid`                  | confidential OIDC client ID and Keycloak UMA audience                                                                                                                 |
| `oiclientsecret`              | confidential-client secret; must be injected securely                                                                                                                 |
| `oiredirectendpoint`          | exact callback URL used in both authorization and token exchange                                                                                                      |
| `oiuserinfo`                  | Keycloak userinfo endpoint template                                                                                                                                   |
| `oilogoutendpoint`            | Keycloak logout URL template                                                                                                                                          |
| `oiauthendpoint`              | Keycloak authorization endpoint template                                                                                                                              |
| `oikeycloaktokenendpoint`     | Keycloak token endpoint template for code exchange, refresh, and UMA decisions                                                                                        |
| `oildaptokenendpoint`         | Keycloak broker endpoint that returns the upstream boundary token                                                                                                     |
| `loginurl`                    | URL returned by `getLoginUrl`                                                                                                                                         |
| `redirectafterlogin`          | redirect target after callback and by the root `/logout` route                                                                                                        |
| `oisidkey`, `oisecretkeys`    | retained schema/legacy fields; the active JWT verifier does not use them                                                                                              |

> [!IMPORTANT]
> `oiidentitysource` parsing is intentionally permissive in the current code: `keycloak`/`kc` selects Keycloak, `auto`/`hybrid`/`mixed` selects automatic mode, and **every other value** selects LDAP-boundary mode. Use the exact documented values so a typo does not silently change authentication behavior.

### Audience overrides

The verifier always requires a non-empty audience. Environment variables take precedence over `oiclientid` in this order:

| Token                       | Override priority                                                                                               |
| --------------------------- | --------------------------------------------------------------------------------------------------------------- |
| Keycloak ID token           | `OIDC_ID_TOKEN_AUDIENCE`, `KEYCLOAK_ID_TOKEN_AUDIENCE`, `AUTH_ID_TOKEN_AUDIENCE`, then `oiclientid`             |
| Keycloak access token       | `OIDC_ACCESS_TOKEN_AUDIENCE`, `KEYCLOAK_ACCESS_TOKEN_AUDIENCE`, `AUTH_ACCESS_TOKEN_AUDIENCE`, then `oiclientid` |
| LDAP/ADFS boundary ID token | the `resource` returned by the broker token endpoint                                                            |

### Safe example: direct Keycloak identity

```json
{
  "preferredidp": null,
  "oiidentitysource": "keycloak",
  "oiallowinsecuretls": false,
  "oikeycloakbase": "https://keycloak.example.org",
  "oirealm": "ezf",
  "oiclientid": "ezf-backend",
  "oiclientsecret": "${INJECT_AT_RUNTIME}",
  "oiredirectendpoint": "https://backend.example.org/redirect",
  "oiuserinfo": "{}/realms/{}/protocol/openid-connect/userinfo",
  "oiauthendpoint": "{}/realms/{}/protocol/openid-connect/auth",
  "oikeycloaktokenendpoint": "{}/realms/{}/protocol/openid-connect/token",
  "oilogoutendpoint": "{}/realms/{}/protocol/openid-connect/logout?client_id={}&post_logout_redirect_uri=https://app.example.org/",
  "oiuserkeys": "sub;unique_name;preferred_username;given_name;family_name",
  "oiusergroupkeys": "groups;et-users;mv/onco;mv/humgen"
}
```

### Safe example: Keycloak-brokered LDAP/ADFS boundary identity

```json
{
  "preferredidp": "corporate-idp",
  "oiidentitysource": "ldap",
  "oiallowinsecuretls": false,
  "oikeycloakbase": "https://keycloak.example.org",
  "oirealm": "ezf",
  "oiclientid": "ezf-backend",
  "oiclientsecret": "${INJECT_AT_RUNTIME}",
  "oiredirectendpoint": "https://backend.example.org/redirect",
  "oildapconfigurationendpoint": "https://adfs.example.org/adfs/.well-known/openid-configuration",
  "oildaptokenendpoint": "{}/realms/{}/broker/corporate-idp/token",
  "oiuserkeys": "sub;unique_name;preferred_username;given_name;family_name",
  "oiusergroupkeys": "groups;et-users;mv/onco;mv/humgen"
}
```

The backend does not substitute `${INJECT_AT_RUNTIME}` itself. The placeholder only indicates that a deployment-time secret process must provide the real value or generate a protected configuration file.

## Login, Keycloak, and LDAP/ADFS

### Terminology: there is no direct LDAP bind in BackendSrv

Despite names such as `oildaptokenendpoint`, the backend does **not** open an LDAP connection, bind with a service account, or search an LDAP directory. The browser always starts at the Keycloak authorization endpoint.

In LDAP/ADFS mode:

1. Keycloak authenticates the user itself or redirects to an identity provider configured in Keycloak.
2. The identity-provider alias can be selected with `preferredidp`/`kc_idp_hint`.
3. After the normal Keycloak code exchange, BackendSrv calls Keycloak's broker token endpoint with the Keycloak access token.
4. Keycloak returns an upstream/boundary `id_token` and its `resource` audience.
5. BackendSrv verifies that token against `oildapconfigurationendpoint` using OIDC discovery and JWKS.

The actual LDAP federation, LDAP password validation, ADFS connection, or external OIDC broker setup belongs to Keycloak and the upstream identity system—not to this Rust service.

### Login architecture

```mermaid
flowchart LR
    Browser[Browser]
    Login[Backend /login]
    Keycloak[Keycloak authorization endpoint]
    IdP[Optional LDAP / ADFS / external IdP]
    Callback[Backend /redirect]
    Token[Keycloak token endpoint]
    Broker[Keycloak broker token endpoint]
    KCV[Keycloak discovery + JWKS]
    BoundaryV[Boundary discovery + JWKS]
    Session[Server-side session + sid_token cookie]

    Browser --> Login
    Login -->|state, redirect_uri, optional kc_idp_hint| Keycloak
    Keycloak <--> IdP
    Keycloak -->|authorization code + state| Callback
    Callback --> Token
    Token -->|access, ID, refresh tokens| Callback
    Callback --> KCV
    Callback -. ldap or auto .-> Broker
    Broker -. boundary ID token + resource .-> Callback
    Callback -. ldap or auto .-> BoundaryV
    Callback --> Session
    Session --> Browser
```

### Authorization Code sequence

```mermaid
sequenceDiagram
    autonumber
    participant B as Browser
    participant API as BackendSrv
    participant KC as Keycloak
    participant UP as Upstream IdP
    participant JWKS as OIDC discovery / JWKS

    B->>API: GET /login
    API->>API: Generate random state and private 10-minute cookie
    API-->>B: Redirect to Keycloak auth endpoint
    opt preferredidp is configured
        API-->>KC: kc_idp_hint=<alias>
    end
    KC->>UP: Optional brokered authentication
    UP-->>KC: Upstream identity result
    KC-->>B: Redirect /redirect?code=...&state=...
    B->>API: GET /redirect
    API->>API: Constant-time state comparison and cookie removal
    API->>KC: Exchange code using client credentials
    KC-->>API: access_token, optional id_token, refresh_token
    API->>JWKS: Load Keycloak discovery and signing keys
    opt LDAP-boundary or auto mode
        API->>KC: GET broker token endpoint with Keycloak bearer token
        KC-->>API: boundary id_token and resource
        API->>JWKS: Load boundary discovery and signing keys
    end
    API->>API: Validate signatures, claims, audience, groups; persist user
    API-->>B: sid_token cookie and redirectafterlogin
```

The state cookie is private/encrypted by Rocket, `HttpOnly`, `SameSite=Lax`, uses the configured `Secure` flag, and expires after ten minutes. The current implementation does not add PKCE or an OIDC `nonce`; see [Security and known limitations](#security-and-known-limitations).

### Identity-source modes

```mermaid
flowchart TD
    Start[Keycloak code exchange completed]
    Mode{oiidentitysource}
    KC[Validate Keycloak identity token]
    LDAP[Fetch and validate broker/boundary token]
    Fall{Boundary flow successful?}
    Session[Validate Keycloak access token and groups\ncreate server session]
    Fail[Reject login]

    Start --> Mode
    Mode -->|keycloak / kc| KC
    Mode -->|ldap| LDAP
    Mode -->|auto / hybrid / mixed| Fall
    Fall -->|yes| LDAP
    Fall -->|no| KC
    LDAP -->|verification succeeds| Session
    LDAP -->|verification fails in explicit LDAP mode| Fail
    KC -->|verification succeeds| Session
    KC -->|verification fails| Fail
```

| Mode       | Identity claims come from                                     | Keycloak access token                                 | Failure behavior                                                        | Recommended use                                                                                  |
| ---------- | ------------------------------------------------------------- | ----------------------------------------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| `keycloak` | Keycloak ID token, or access token if no ID token is returned | independently verified; groups are read from it       | fail closed                                                             | direct Keycloak users or Keycloak user federation where Keycloak-issued claims are authoritative |
| `ldap`     | boundary ID token returned by Keycloak's broker endpoint      | independently verified; groups are still read from it | fail closed if boundary discovery, token retrieval, or validation fails | mandatory upstream LDAP/ADFS identity semantics                                                  |
| `auto`     | tries boundary identity first, then direct Keycloak identity  | independently verified in either path                 | **falls back to Keycloak on boundary failure**                          | migrations and controlled mixed environments only                                                |

> [!WARNING]
> `auto` is a deliberate availability-oriented fallback. If an LDAP/ADFS boundary token is a security requirement, use explicit `ldap` mode; otherwise an unavailable/misconfigured boundary can result in a valid direct-Keycloak session.

### OIDC/JWKS verification

For each required provider, `OidcVerifier`:

1. downloads the discovery document;
2. reads `issuer` and `jwks_uri`;
3. downloads JWKS;
4. accepts only RSA keys whose optional `alg` is `RS256` and optional `use` is `sig`;
5. creates a reusable `DecodingKey` from each JWK's RSA `n` and `e` values;
6. stores the public key by `kid`;
7. requires an RS256 JWT header and a known, non-empty `kid`;
8. verifies the signature, issuer, audience, `exp`, and `nbf`;
9. requires `exp`, `iss`, and `aud` claims.

Keys are loaded during login and again during refresh. There is no independent periodic JWKS refresh between those events.

### User and group claim mapping

`oiuserkeys` is interpreted as:

```text
user-id-claim;primary-username-claim;fallback-username-claim;given-name-claim;family-name-claim
```

Defaults are `sub`, `unique_name`, `preferred_username`, `given_name`, and `family_name`. If the primary username is empty, the fallback username is used.

`oiusergroupkeys` is interpreted as:

```text
group-claim;allowed-group-1;allowed-group-2;...
```

The claim may be a JSON array or a comma/semicolon-separated string. Group comparisons trim whitespace, remove a leading slash, and compare lowercase values. Authentication fails unless at least one configured allowed group is present.

After successful token and group validation, the service constructs a user object and calls `processPersistUser`. Login fails if the user cannot be persisted.

### Keycloak client checklist

Configure and verify all of the following:

- the realm in `oirealm` exists;
- the confidential client ID matches `oiclientid` and the client secret is supplied securely;
- Authorization Code/Standard Flow is enabled;
- the exact `oiredirectendpoint` is an allowed redirect URI;
- frontend origins and backend CORS `allowedOrigins` match exactly;
- `openid email profile` scopes and required user claims are available;
- a group mapper writes the configured group claim into the **access token**;
- token audience mappers produce the expected ID- and access-token audiences, or the audience override environment variables are set;
- Keycloak Authorization Services, resources, scopes, and policies are configured for non-whitelisted routes;
- provider logout accepts the configured post-logout redirect URI;
- when using a broker, the identity-provider alias matches both `preferredidp` and the path in `oildaptokenendpoint`.

### LDAP/ADFS boundary checklist

- configure LDAP federation, ADFS, or the external provider in Keycloak;
- expose an OIDC discovery document with issuer and JWKS for the boundary token;
- set `oildapconfigurationendpoint` to that discovery URL;
- ensure Keycloak's broker token endpoint returns an `id_token` and a non-empty `resource`;
- ensure the boundary token's `aud` matches the returned `resource`;
- include all claims named by `oiuserkeys` in the boundary token;
- keep the group claim in the Keycloak access token, because group validation does not use the boundary token;
- use trusted certificates and keep `oiallowinsecuretls=false` in production.

## Authentication sessions and token refresh

### Session model

The browser receives only an opaque random 32-byte URL-safe session ID in the `sid_token` cookie. Tokens remain in an in-memory `HashMap` inside the backend process:

- identity token and identity source;
- expected identity-token audience/resource;
- Keycloak access token;
- optional Keycloak refresh token;
- access/refresh expiration timestamps;
- server-session expiration timestamp.

The initial session cookie uses path `/`, `SameSite=Lax`, configured `Secure`/`HttpOnly`, configured expiry, and a non-localhost domain when configured.

> [!NOTE]
> Sessions disappear on process restart and are not shared across replicas. A load-balanced deployment therefore needs sticky sessions or, preferably, a shared server-side session store implemented in the application.

### Protected-request validation

```mermaid
sequenceDiagram
    autonumber
    participant C as Client
    participant G as AuthenticateToken guard
    participant S as In-memory session store
    participant KC as Keycloak
    participant V as OIDC verifiers

    C->>G: Request with sid_token
    G->>S: Resolve stored token state
    alt Access token near expiry (60-second skew)
        G->>KC: Refresh token grant
        KC-->>G: New Keycloak tokens
        G->>V: Reload discovery/JWKS and revalidate
        opt LDAP-boundary session
            G->>KC: Fetch fresh broker/boundary token
        end
        G->>S: Replace stored token state
    end
    G->>V: Validate identity token
    G->>V: Validate Keycloak access token
    G->>KC: GET userinfo with access token
    KC-->>G: Successful userinfo response
    G->>G: Revalidate configured group membership
    G-->>C: Continue request and renew session cookie
```

A per-session asynchronous lock prevents concurrent requests from refreshing the same session simultaneously. Any final validation or refresh failure logs the user out and removes the server-side token state.

The `userinfo` call must succeed for every protected request, even though the current guard primarily derives user details from the validated identity token.

### Logout behavior

| Route               | Actual behavior                                                                      |
| ------------------- | ------------------------------------------------------------------------------------ |
| `GET /getLogoutUrl` | authenticated route returning the configured Keycloak end-session URL                |
| `GET /getlogout`    | authenticated route that attempts to remove the server-side session and local cookie |
| `GET /logout`       | root route that only redirects to `redirectafterlogin`                               |

A frontend should explicitly coordinate local session removal and provider logout. Do not assume that visiting `/logout` alone terminates either the backend session or the Keycloak session.

## Authorization with Keycloak UMA

Authentication establishes who the user is. `AuthorizeToken` then decides whether the authenticated user may invoke a domain endpoint.

```mermaid
flowchart TD
    Request[Authenticated request]
    Path[Normalize path and nested query]
    White{Path in WhiteList?}
    Group[For each group matching MV/subgroup]
    Claims[Build process-specific claim token]
    Scope[Map HTTP method to read/write/delete]
    UMA[POST UMA ticket decision to Keycloak token endpoint]
    Allow[Allow]
    Deny[403 Forbidden]

    Request --> Path --> White
    White -->|yes| Allow
    White -->|no| Group
    Group --> Claims --> Scope --> UMA
    UMA -->|result=true| Allow
    UMA -->|false or no applicable group| Deny
```

Scopes are derived from the HTTP method: `GET` and other methods map to `read`, `POST`/`PUT`/`PATCH` to `write`, and `DELETE` to `delete`.

Only normalized groups with an `MV/<subgroup>` structure participate in UMA resource decisions. A group such as `et-users` can satisfy the login allowlist but does not by itself generate an UMA resource permission.

### Current authorization classification

The supplied templates classify these paths as `WhiteList`:

```text
/version
/getlogouturl
/getlogout
/gettablerowcount
/getpatientlist
/getprocesslistbyid
/getprocessbyid
/getrecursiveformbyid
/getfieldextension
/persistlogfromui
/persistprocesstemplate
/persistprocessform
/persistrecursiveprocessform
/persistpatient
```

`/getformbyid` is `ResourceTemplateBlackList`; `/getviewbyprocessidrowcount` and `/getviewbyprocessid` are `ResourceProcessRelatedBlackList` and therefore use process-specific UMA claims.

`WhiteList` means “skip UMA after authentication”, not “public”. Most routes still require a valid session because their handlers contain `AuthorizeToken`. Review especially the whitelisted persistence endpoints before production deployment.

## REST API

### Base URL

All current configuration templates use a root `baseUrlExtension`:

```bash
ORIGIN='http://127.0.0.1:8081'
BASE_URL="$ORIGIN"
```

If `baseUrlExtension` is changed, append it to `BASE_URL`. `/login`, `/redirect`, `/logout`, and `/isAuthenticated` remain mounted at the server root in login mode.

### Nested `query` parameter

Many read endpoints expect one outer parameter named `query`, whose value is another query string:

```text
?query=template=true&includeinactives=false
```

Encode it as one value:

```bash
curl --get "$BASE_URL/getProcessListById" \
  --data-urlencode 'query=template=true&includeinactives=false' \
  --cookie cookies.txt
```

Without encoding, intermediaries may interpret the inner `&` as a second outer parameter.

### General and authentication routes

| Method | Path                           | Build mode | Description                                                           |
| ------ | ------------------------------ | ---------- | --------------------------------------------------------------------- |
| `GET`  | `/version`                     | both       | returns backend version information                                   |
| `GET`  | `/getLoginUrl`                 | both       | returns configured login URL; no-login mode redirects to the frontend |
| `GET`  | `/login`                       | login only | starts the Keycloak Authorization Code flow                           |
| `GET`  | `/redirect?code=...&state=...` | login only | callback, state validation, token exchange, and session creation      |
| `GET`  | `/isAuthenticated`             | login only | validates the current session                                         |
| `GET`  | `/getLogoutUrl`                | login only | returns provider logout URL                                           |
| `GET`  | `/getlogout`                   | login only | removes backend session/cookie                                        |
| `GET`  | `/logout`                      | login only | redirects to `redirectafterlogin` only                                |

### Read routes

Append the paths to `BASE_URL`.

| Method | Path                          | Inner `query` value                                                                            |
| ------ | ----------------------------- | ---------------------------------------------------------------------------------------------- |
| `GET`  | `/getTableRowCount`           | `table=patients[&filter=<Base64 JSON>]`                                                        |
| `GET`  | `/getPatientList`             | `table=patients[&filter=<Base64 JSON>]`                                                        |
| `GET`  | `/getProcessListById`         | templates: `template=true[&includeinactives=false]`; patient: `template=false&pid=<patientId>` |
| `GET`  | `/getProcessById`             | `template=<bool>&pid=<processId-or-processValueId>[&includeinactives=false]`                   |
| `GET`  | `/getFormById`                | `template=<bool>&pid=<processId-or-processValueId>&fid=<formId>[&includeinactives=false]`      |
| `GET`  | `/getRecursiveFormById`       | `pid=<processValueId>&fid=<formId>&pfvid=<parentFormValueId>[&cfvid=<childFormValueId>]`       |
| `GET`  | `/getFieldExtension`          | `formid=<formId>&fieldid=<fieldId>&optionnames=<names>[&formvalueid=<formValueId>]`            |
| `GET`  | `/getViewByProcessIdRowCount` | `table=patients&pid=<processId>[&filter=<Base64 JSON>]`                                        |
| `GET`  | `/getViewByProcessId`         | `table=patients&pid=<processId>[&filter=<Base64 JSON>]`                                        |

The current table validator accepts `patients` for table-based operations.

Examples:

```bash
curl --get "$BASE_URL/getPatientList" \
  --data-urlencode 'query=table=patients' \
  --cookie cookies.txt
```

```bash
curl --get "$BASE_URL/getFormById" \
  --data-urlencode 'query=template=false&pid=PROCESS_VALUE_ID&fid=FORM_ID' \
  --cookie cookies.txt
```

### Persistence routes

| Method | Path                           | Body                                                |
| ------ | ------------------------------ | --------------------------------------------------- |
| `POST` | `/persistLogFromUi`            | `LogFromUx` object                                  |
| `POST` | `/persistProcessTemplate`      | process-template JSON expected by the domain plugin |
| `POST` | `/persistProcessForm`          | `WrapupProcess`                                     |
| `POST` | `/persistRecursiveProcessForm` | `WrapupRecursiveProcess`                            |
| `POST` | `/persistPatient`              | `WrapupPatient`                                     |

Minimal process-form wrapper:

```json
{
  "is_new": false,
  "process_value_id": "PROCESS_VALUE_ID",
  "patient_id": "PATIENT_ID",
  "process_id": "PROCESS_ID",
  "process_form": {
    "...": "complete Form object"
  }
}
```

Minimal patient wrapper:

```json
{
  "is_new": true,
  "patient_core": {
    "...": "complete PatientCore object"
  }
}
```

### Genetic-variant routes

These routes are implemented by [`VariantFilter`](Plugins/VariantFilter/README.md):

| Method | Path           | Body                                 | Purpose                                                                                 |
| ------ | -------------- | ------------------------------------ | --------------------------------------------------------------------------------------- |
| `POST` | `/loadSnvData` | `{ "patient_ids": ["<uuid>", ...] }` | load, validate, normalize, and publish one SNV-cache generation for the current session |
| `GET`  | `/getSnvCache` | none                                 | return the current session's diagnostic SNV cache                                       |

Successful dispatch requires both `LoadSnvData -> VariantFilter` and `GetSnvCache -> VariantFilter` in the active `function_modules` configuration. Those mappings exist in the checked-in dev, prod, and test templates, but not in the generic, Swagger-dev, or currently staged configuration.

> [!WARNING]
> In the current login-enabled source path, both routes access `authorized.user.session_key`, while `AuthenticateToken` does not define a `session_key` field. Resolve this contract mismatch before treating the authenticated SNV routes as build-ready. The no-login path derives a local cache key separately. See the [VariantFilter README](Plugins/VariantFilter/README.md#rest-routes) for the cache and publication semantics.

### Swagger and CORS

With `swagger`, the current root prefix produces:

```text
http://127.0.0.1:8081/docs
http://127.0.0.1:8081/openapi.json
```

Each read operation also has a `Test` redirect route for easier nested-query input in Swagger UI.

CORS uses an exact `allowedOrigins` match, enables credentials, allows `content-type` and `x-api-key`, and advertises `POST, GET, PATCH, OPTIONS`. A disallowed preflight receives `403`.

## Administrative CLI

Operational commands are protected by knowledge of Rocket's effective `secret_key`. Authorization runs before configuration, plugins, or database operations are initialized.

### Preferred wrapper

```bash
./02-ezf-backend.sh init
./02-ezf-backend.sh status
./02-ezf-backend.sh connect
./02-ezf-backend.sh sysuser
./02-ezf-backend.sh import patient.json process.json
./02-ezf-backend.sh import --dir ./import-data
./02-ezf-backend.sh import --template process-template.json
./02-ezf-backend.sh export ./export
./02-ezf-backend.sh export --template ./export
./02-ezf-backend.sh server
```

The secret directory is created with mode `700` and the file with mode `600`. The wrapper refuses symbolic-link secret sources and never prints the key.

### Direct binary options

```text
-u, --sysuser
-c, --connect
-i, --import <directory-or-comma-separated-files>
-e, --export <directory>
-d, --dir
-t, --template
--secret-key-file <file>
--secret-key-stdin
```

Credential-source priority:

1. `--secret-key-file`
2. `--secret-key-stdin`
3. `EZFBACKEND_CLI_SECRET_KEY_FILE`
4. `EZFBACKEND_CLI_SECRET_KEY`

Do not pass the secret itself as a command-line argument. The expected key is loaded through Rocket's normal configuration chain, including `ROCKET_SECRET_KEY`.

### Exit codes

| Code | Meaning                         |
| ---: | ------------------------------- |
|  `0` | success                         |
|  `1` | system-user operation failed    |
|  `2` | import failed                   |
|  `3` | export failed                   |
|  `4` | database connection test failed |
|  `5` | startup preparation failed      |
|  `6` | API startup failed              |
|  `7` | CLI secret authorization failed |
|  `8` | invalid CLI option combination  |

The CLI secret is only an effective boundary when untrusted callers cannot replace both Rocket's expected configuration and the supplied credential. Protect `ROCKET_CONFIG`, the environment, the binary, and the secret file with operating-system permissions.

## Build and deployment

### Build pipeline

```mermaid
flowchart TD
    Env[EZFBACKEND_* variables]
    Run[run_make.sh / run_make_dev.sh]
    Edit[set_enviro.sh\nedits Cargo manifests]
    Secret[02-ezf-backend.sh init]
    Cargo[cargo build]
    Target[target/debug or target/release]
    Stage[make.sh copies config\nand moves plugin libraries]
    Deploy[deployment/debug or release]
    Runtime[BackendSrv runtime]

    Env --> Run
    Run --> Edit
    Run --> Secret
    Edit --> Cargo
    Cargo --> Target
    Target --> Stage
    Stage --> Deploy
    Deploy --> Runtime
```

### Important script behavior

- `run_make.sh` builds release only, hard-codes `login_required`, and removes parts of `target/release` afterward.
- `run_make_dev.sh` builds debug and release and honors `EZFBACKEND_LOGIN_REQUIRED=0`.
- `set_enviro.sh` edits every matching `Cargo*.toml`, changes versions/features, and creates `.bak` files.
- `make.sh` decides debug/release from argument count, not from parsed Cargo options.
- `make.sh` **moves** plugin libraries out of `target`, so later operations may require rebuilding them.
- staging requires existing `database.ini` files even though they should not be committed.
- current scripts do not use `cargo --locked`; the Dockerfiles additionally execute `cargo update`.

For a compile-only check that does not stage plugins:

```bash
cargo check --workspace --all-targets
cargo test --workspace --no-run
```

A plain Cargo build does not create the complete runtime plugin tree.

### Feature selection

`BackendSrv` itself does not declare `swagger`, `login_required`, or Docker features. Those selections are located in dependency manifests:

- `UserApi` default feature: `login_required` or `no_login_required`;
- `BackendSrv -> UserApi` dependency feature: `swagger` or `noswagger`;
- `Common` dependency features: `docker`/`without_docker` and database features.

Do not invoke `cargo build -p BackendSrv --features swagger,login_required`; those are not `BackendSrv` features in the current manifest.

## Plugin system

EZF-Backend separates domain orchestration from database access through dynamically loaded Rust libraries. Detailed, plugin-specific behavior now lives next to each plugin instead of being duplicated in this document.

### Plugin documentation

| Plugin           | Type                 | Current role and activation                                                                                           | Documentation                                                                                     |
| ---------------- | -------------------- | --------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| `ProcessTracker` | domain/orchestration | primary router for process, form, view, persistence, import, and export; mapped in all checked-in main configurations | [README](Plugins/ProcessTracker/README.md) · [Deutsch](Plugins/ProcessTracker/README_DE.md)       |
| `VariantFilter`  | domain/cache         | SNV loading and session-scoped cache; mapped only in dev/prod/test templates                                          | [README](Plugins/VariantFilter/README.md) · [Deutsch](Plugins/VariantFilter/README_DE.md)         |
| `Panels`         | domain               | built and staged, but not mapped; normal dispatch requires a `buildProtocol()` implementation first                   | [README](Plugins/Panels/README.md) · [Deutsch](Plugins/Panels/README_DE.md)                       |
| `MolgenDB`       | database             | Microsoft SQL Server implementation used by ProcessTracker and VariantFilter                                          | [README](Plugins/Database/MolgenDB/README.md) · [Deutsch](Plugins/Database/MolgenDB/README_DE.md) |
| `Onkostar`       | database             | MySQL patient-identifier source; built/staged but not selected by current ProcessTracker builders                     | [README](Plugins/Database/Onkostar/README.md) · [Deutsch](Plugins/Database/Onkostar/README_DE.md) |

### Common loading and dispatch contract

The loader scans the configured plugin directories for the platform-specific dynamic-library extension, resolves the exported `Instantiate` symbol, obtains a boxed `IPlugin`, and calls `on_load()`. A normal domain request then follows this contract:

1. `function_modules` maps the configured function name to a domain plugin;
2. the host calls `buildProtocol(function, params)`;
3. `domainSetup(path, protocol)` creates or selects the operation;
4. `IDomain::apply(user)` executes it;
5. a domain plugin may resolve a database plugin and delegate a database protocol.

A library being present on disk does not activate its functions. The library must be staged, load successfully, and be selected by the active mapping. Database plugins additionally need their own configuration and secret material in the expected runtime directory.

### Adding a plugin

1. add a workspace crate with `[lib] crate-type = ["cdylib"]` (optionally also `"rlib"` for direct tests);
2. implement `IPlugin` and the required domain/database interfaces;
3. export `Instantiate` with the project macro;
4. add the library and any runtime files to the staging scripts;
5. map domain functions in the selected `function_modules` configuration;
6. document the plugin in its own `README.md` and `README_DE.md` and link it in the table above;
7. build host and plugins with a compatible toolchain and dependency graph;
8. test loading, dispatch, errors, concurrency, and both debug/release layouts.

> [!WARNING]
> The current `PluginManager::load_plugin` does not retain the `libloading::Library` handle after returning the plugin object. Dropping the handle can unload code still referenced by the Rust trait object. Fix the loader so the `Library` lives at least as long as the plugin before treating dynamic loading/unloading as production-safe. Rust trait objects also do not provide a stable cross-compiler ABI. Plugin-specific concurrency and implementation risks are documented in the linked READMEs.

## Docker, CI, and reverse proxy

### Current Dockerfiles

`Docker/dockerfile_dev`, `dockerfile_test`, and `dockerfile_prod`:

- use `rust:latest` rather than a pinned toolchain;
- install build tools and database dependencies into the final image;
- copy the full project and run `cargo update`;
- build through the mutable shell workflow;
- end with `tail -f /dev/null` instead of starting BackendSrv;
- run as the image's default privileged user.

They are development/build images, not production-ready runtime images. Use a pinned multi-stage build, a minimal runtime image, a non-root user, runtime-mounted configuration/secrets, a health check, and an actual `BackendSrv` entrypoint.

The current `.dockerignore` uses `*.ini.*`, which does not reliably exclude a plain `database.ini`. Verify the build context explicitly.

### GitHub Actions

The supplied development and production workflows are manual `workflow_dispatch` image builds that push to GHCR. They do not currently run formatting, compiler checks, Clippy, unit tests, secret scanning, or image vulnerability checks.

### Reverse proxy

The supplied `Caddyfile` proxies only `POST /redirect`, while the implemented OIDC callback is `GET /redirect`. Update the matcher before using it. A minimal conceptual route is:

```caddyfile
backend.example.org {
    reverse_proxy /redirect 127.0.0.1:8081
    reverse_proxy 127.0.0.1:8081
}
```

Also forward the correct client/proto headers, preserve the public host, and make `oiredirectendpoint`, cookie domain, Keycloak redirect URIs, and frontend URLs agree exactly.

## Testing

Recommended local checks:

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p VariantFilter
cargo test -p MolgenDB
bash -n 00-load_data.sh 01-deploy.sh 02-ezf-backend.sh \
  run_make.sh run_make_dev.sh set_enviro.sh make.sh
```

Integration testing should separately cover:

- Keycloak direct login with valid/invalid signature, issuer, audience, expiry, and group claims;
- LDAP/ADFS boundary login and explicit failure of discovery, broker-token retrieval, signature, or audience;
- `auto` fallback behavior;
- state-cookie mismatch and expiry;
- token refresh and invalidated Keycloak sessions;
- local and provider logout;
- UMA allow/deny for every resource and scope;
- database connection, import/export, and all persistence routes;
- plugin loading on every supported platform, plus the function, cache, and database behavior described in each plugin README;
- VariantFilter mapping, session isolation, cache invalidation, and login/no-login route integration;
- CORS and reverse-proxy behavior with the real public URLs.

Tests requiring real databases or identity providers must use disposable environments and non-production credentials.

## Security and known limitations

### Immediate actions

1. rotate Rocket, OIDC, database, registry, and any other credentials present in the archive or Git history;
2. remove `.secrets`, `database.ini`, registry-login files, logs, dumps, and generated deployment files from commits and build contexts;
3. rewrite Git history where secrets were committed, while recognizing that rotation is still mandatory;
4. configure protected runtime secret injection and least-privilege filesystem ownership;
5. review the authorization whitelist, especially every persistence route.

### Authentication hardening

- add PKCE (`S256`) to the Authorization Code flow;
- generate and validate an OIDC `nonce` for ID tokens;
- consider a stricter parser that rejects unknown `oiidentitysource` values;
- avoid `auto` when boundary identity is mandatory;
- implement bounded JWKS refresh/retry when a valid provider rotates to an unknown `kid` between login and refresh;
- use a shared, encrypted session store for multiple replicas and process restarts;
- reduce the per-request dependency on Keycloak userinfo if local JWT validation is sufficient for the desired policy;
- ensure cookie renewal uses the same domain rules as initial session creation;
- verify local logout cookie deletion for host-only and domain cookies;
- never enable `oiallowinsecuretls` in production.

### Build and runtime hardening

- replace mutable manifest editing with explicit Cargo feature forwarding;
- pin the Rust toolchain and dependencies and build with a maintained lockfile;
- stop running `cargo update` inside image builds;
- retain dynamic-library handles and define a safer plugin ABI;
- remove the re-entrant ProcessTracker-to-MolgenDB plugin-manager lock path;
- resolve the authenticated SNV route/`AuthenticateToken.session_key` mismatch and align the VariantFilter package version;
- replace Docker `tail -f /dev/null` with an unprivileged application entrypoint;
- add compiler/test/security checks to pull requests;
- parameterize hard-coded container names and deployment paths;
- validate every configuration file before startup and fail with field-specific messages.

## Troubleshooting

### `Preparing failed: correct main configuration is missing`

Check:

```bash
export EZFBACKEND_HOME=/absolute/path/to/EZF-Backend
ls -l "$EZFBACKEND_HOME/deployment/config.json"
python3 -m json.tool "$EZFBACKEND_HOME/deployment/config.json" >/dev/null
```

The initial path is hard-coded as `deployment/config.json` below `EZFBACKEND_HOME`.

### Login loops or `/redirect` fails

Verify all of these as exact values:

- public scheme/host/path in `oiredirectendpoint`;
- Keycloak valid redirect URI;
- reverse-proxy routing for **GET** `/redirect`;
- `domain`, `secureCookie`, and HTTPS behavior;
- CORS origin, although browser redirects themselves are not CORS requests;
- private Rocket `secret_key` availability;
- callback `state` cookie path and ten-minute lifetime;
- system clocks on backend, Keycloak, and upstream provider.

### `InvalidAudience`, `InvalidIssuer`, or unknown `kid`

- inspect the token's `iss`, `aud`, and `kid` without logging the full token;
- compare `iss` to the discovery document, not merely to the configured base URL;
- configure Keycloak audience mappers or the documented audience override variables;
- for boundary mode, ensure the returned `resource` equals the boundary token audience;
- confirm the JWKS contains an RS256 signing key with the token's `kid`;
- trigger a new login/refresh after a provider key rotation.

### LDAP mode fails but Keycloak login appears successful

Keycloak browser authentication and backend identity acceptance are separate steps. Check the broker alias, `preferredidp`, `oildaptokenendpoint`, boundary discovery URL, TLS trust, returned `id_token`, `resource` audience, and claims. In `auto` mode inspect warnings because the backend may have fallen back to direct Keycloak identity.

### User is authenticated but receives `403`

First distinguish group rejection from UMA rejection:

- the Keycloak **access token** must contain at least one allowed group from `oiusergroupkeys`;
- non-whitelisted authorization requires an `MV/<subgroup>` group;
- resource, process ID, claim name, scope, Keycloak resource URI, policy, and permission must match;
- nested query values must be URL-encoded so the guard can find `template` and `pid`.

### Session disappears after restart or on another replica

This is expected with the current in-memory session store. Use one process with sticky routing or implement a shared session backend.

### `02-ezf-backend.sh status` shows Cargo, but `server` does nothing

The status function advertises a Cargo fallback, but `run_backend` currently stops after checking executable paths. Build `target/release/BackendSrv`, provide `EZFBACKEND_BINARY`, or fix the script to execute Cargo and fail explicitly when nothing is found.

### Plugin load crashes or behaves unpredictably

Confirm the library layout and extension first. Then address the loader lifetime defect: the `libloading::Library` handle must remain alive for the entire plugin-object lifetime. Rebuild host and plugins together with the same toolchain.

### Docker container stays alive but port 8081 does not respond

The current image command is `tail -f /dev/null`; it does not launch the service. Start the binary explicitly or replace the Dockerfile entrypoint.

## License

Workspace crate metadata declares `MIT OR Apache-2.0`. Verify that the corresponding license texts and all embedded third-party component obligations are included before distribution.

Project authors listed in crate metadata include Anselm Hoppmann, Georg Kohnke, Frederik Voigt, and Jonas Gassenschmidt.
