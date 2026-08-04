# EZF-Backend

[Deutsche Version](README_DE.md)

`EZF-Backend` is a modular Rust backend service for patient, process, form, and view data. It combines a Rocket-based REST API with a dynamically loaded plugin architecture, administrative import/export commands, and database plugins for Microsoft SQL Server and MySQL.

This document describes the latest uploaded project state, using workspace version **3.0.7** and Rust edition **2024**.

> [!CAUTION]
> **Read the security section before publishing or deploying this project.** The supplied project archive contains configuration and helper files that may hold credentials, tokens, or other sensitive values. Any real production secrets must be revoked or rotated and then removed from files, the build context, and Git history.

## Contents

- [Overview](#overview)
- [Architecture](#architecture)
- [Project structure](#project-structure)
- [Requirements](#requirements)
- [Configuration](#configuration)
- [Build and quick start](#build-and-quick-start)
- [Operation and CLI](#operation-and-cli)
- [REST API](#rest-api)
- [OIDC authentication](#oidc-authentication)
- [Plugin system](#plugin-system)
- [Automation and helper scripts](#automation-and-helper-scripts)
- [Docker](#docker)
- [Testing and quality assurance](#testing-and-quality-assurance)
- [Security](#security)
- [Troubleshooting](#troubleshooting)
- [Development notes](#development-notes)
- [License](#license)

## Overview

### Main capabilities

- Rocket REST API with optional OpenAPI/Swagger UI
- two API build modes: `login_required` and `no_login_required`
- OIDC Authorization Code flow designed for Keycloak-compatible providers
- patient, process, form, recursive-form, and view queries
- persistence of patients, process forms, recursive forms, and process templates
- JSON import and export through the command line
- dynamically loaded domain and database plugins (`.so`, `.dylib`, `.dll`)
- Microsoft SQL Server, MySQL, and ODBC components
- configurable CORS, cookies, logging, and OIDC settings
- separate debug and release deployment directories

### Current checkout

| Property                                                   | Value in the uploaded project |
| ---------------------------------------------------------- | ----------------------------- |
| Workspace version                                          | `3.0.7`                       |
| Rust edition                                               | `2024`                        |
| Server binary                                              | `BackendSrv`                  |
| HTTP framework                                             | Rocket `0.5.1`                |
| Default address                                            | `0.0.0.0:8081`                |
| API prefix in the supplied main configuration              | `/ezfBackend`                 |
| Login mode in the manifests                                | `login_required`              |
| API documentation in the manifests                         | `swagger`                     |
| `Common` runtime profile                                   | `docker` and `db_mssql`       |
| Primary database plugin in the current ProcessTracker flow | `MolgenDB`                    |

The build scripts can alter the login, Swagger, and Docker feature selection in the manifests before compilation. The table therefore describes the unmodified starting state of the uploaded project.

## Architecture

### Component overview

```mermaid
flowchart LR
    Browser[Browser or API client]
    Operator[Operator or CLI]

    subgraph Service[Backend process]
        BackendSrv["BackendSrv<br/>CLI and process startup"]
        UserApi["UserApi<br/>Rocket REST API"]
        Handlers[REST handlers and guards]
        UseCases["UseCases<br/>Protocols and PatientManager"]
        PluginManager["PluginManager<br/>libloading"]
        Infrastructure["Infrastructure<br/>Configuration and data sources"]
        Entities["Entities<br/>DTOs and repositories"]
        Common["Common<br/>Logging, networking, DB helpers"]
    end

    subgraph DomainPlugins[Domain plugins]
        ProcessTracker[ProcessTracker]
        Panels[Panels]
    end

    subgraph DatabasePlugins[Database plugins]
        MolgenDB["MolgenDB<br/>MS SQL Server"]
        Onkostar["Onkostar<br/>MySQL"]
    end

    MSSQL[(Microsoft SQL Server)]
    MySQL[(MySQL / MariaDB)]

    Browser --> UserApi
    Operator --> BackendSrv
    BackendSrv --> UserApi
    UserApi --> Handlers
    Handlers --> UseCases
    Handlers --> Infrastructure
    UseCases --> PluginManager
    PluginManager --> ProcessTracker
    PluginManager --> Panels
    ProcessTracker --> MolgenDB
    ProcessTracker -. extension possible .-> Onkostar
    MolgenDB --> MSSQL
    Onkostar --> MySQL
    Infrastructure --> Entities
    UseCases --> Entities
    UserApi --> Entities
    Infrastructure --> Common
    UseCases --> Common
    UserApi --> Common
```

In the current implementation, `ProcessTracker` builds its database protocols for `MolgenDB`. `Onkostar` is compiled and staged as a separate database plugin, but it is not the default path for the currently mapped functions without changing the domain plugin or protocol selection.

### Workspace crate responsibilities

| Crate or directory          | Responsibility                                                                            |
| --------------------------- | ----------------------------------------------------------------------------------------- |
| `BackendSrv`                | Binary entry point, CLI parsing, startup, API launch, import, export, and connection test |
| `UserApi`                   | Rocket routes, request guards, authorization, OIDC, CORS, error responses, and OpenAPI    |
| `UseCases`                  | Domain protocols, `PatientManager`, plugin abstractions, and the dynamic plugin manager   |
| `Infrastructure`            | Main-configuration loading, data sources, and construction of concrete operations         |
| `Entities`                  | Domain objects, DTOs, repository types, persistence structures, and errors                |
| `Common`                    | Logging, URL/network helpers, authentication helpers, and MSSQL, MySQL, and ODBC access   |
| `Plugins/ProcessTracker`    | Process, form, persistence, import, and export operations                                 |
| `Plugins/Panels`            | Additional domain plugin; not used by the current `function_modules` mapping              |
| `Plugins/Database/MolgenDB` | Microsoft SQL Server plugin; cache support enabled by default                             |
| `Plugins/Database/Onkostar` | MySQL plugin using, among other libraries, Diesel and SQLx                                |
| `welds*`                    | Embedded or adapted ORM and connection components                                         |
| `odbc-rs`                   | Embedded ODBC library                                                                     |

### Typical request flow

```mermaid
sequenceDiagram
    autonumber
    participant C as API client
    participant R as Rocket / UserApi
    participant H as Handler / auth guards
    participant A as ApiCalls
    participant M as function_modules
    participant PM as PluginManager
    participant PT as ProcessTracker
    participant DBP as MolgenDB plugin
    participant DB as MS SQL Server

    C->>R: GET or POST below baseUrlExtension
    R->>H: Route, query, and optional session cookie
    H->>H: Validate query and authorize user
    H->>A: Execute domain operation
    A->>M: Resolve function to a domain plugin
    M-->>A: ProcessTracker
    A->>PM: Load plugin or use existing instance
    PM->>PT: buildProtocol and domainSetup
    PT->>DBP: Execute database protocol
    DBP->>DB: Parameterized query or persistence
    DB-->>DBP: Result
    DBP-->>PT: Repository
    PT-->>A: OperationResponse
    A-->>H: Domain object or ErrorData
    H-->>C: JSON and HTTP status
```

Patient listing and patient counting currently build a general database protocol directly for `MolgenDB`; the domain-plugin step shown above primarily applies to mapped process, form, view, and persistence operations.

## Project structure

```text
EZF-Backend/
├── BackendSrv/                         # executable service and CLI
├── UserApi/                            # Rocket REST API
├── UseCases/                           # use cases and plugin system
├── Infrastructure/                    # configuration and data sources
├── Entities/                          # domain models and repositories
├── Common/                            # cross-cutting functionality
├── Plugins/
│   ├── Panels/                        # domain plugin
│   ├── ProcessTracker/                # domain plugin
│   └── Database/
│       ├── MolgenDB/                  # MS SQL database plugin
│       └── Onkostar/                  # MySQL database plugin
├── welds/                             # ORM component
├── welds-connections/                 # database connections
├── welds-macros/                      # procedural macros
├── odbc-rs/                           # ODBC component
├── Config/                            # environment templates
├── deployment/                        # runtime configuration and plugins
├── Docker/                            # Dockerfiles and image scripts
├── Queries/                           # SQL and helper queries
├── TestData/                          # test data
├── docs/                              # additional diagrams and documents
├── Cargo.toml                         # workspace manifest
├── Cargo.lock
├── Rocket.toml                        # Rocket server configuration
├── set_enviro.sh                      # alters build selection in manifests
├── make.sh                            # Cargo build plus deployment staging
├── run_make.sh                        # release build
└── run_make_dev.sh                    # debug and release build
```

## Requirements

### Base environment

- a Rust toolchain supporting edition 2024
- Cargo
- C/C++ build tools and `pkg-config`, depending on platform and database drivers
- typically `unixodbc` and `unixodbc-dev` on Linux
- MySQL/MariaDB client and development libraries where required by the Onkostar plugin
- a reachable Microsoft SQL Server or MySQL/MariaDB instance for integration tests and operation
- an OIDC provider for `login_required` mode
- optionally Docker, tmux, and Caddy

The `openssl` and `reqwest` crates are partly configured with vendored TLS. Native database and ODBC dependencies may still require additional system packages.

For `aarch64-apple-darwin`, `.cargo/config.toml` currently assumes `/opt/homebrew/lib` and `-lodbc`. An alternative root-level `config.toml` contains a direct Homebrew unixODBC linker path. Review or replace these machine-specific paths on other macOS installations.

### Platform-specific shared libraries

| Operating system | `EZFBACKEND_SHAREDLIBS` | Typical file                                      |
| ---------------- | ----------------------: | ------------------------------------------------- |
| Linux            |                    `so` | `libProcessTracker.so`                            |
| macOS            |                 `dylib` | `libProcessTracker.dylib`                         |
| Windows          |                   `dll` | `ProcessTracker.dll` or a toolchain-specific name |

The staging scripts expect the exact file names used in `make.sh`. The supplied shell scripts do not define a dedicated Windows build path.

## Configuration

### Required environment variables

| Variable                    | Purpose                                                                                | Example                         |
| --------------------------- | -------------------------------------------------------------------------------------- | ------------------------------- |
| `EZFBACKEND_HOME`           | Absolute project/runtime root; effectively required for configuration and plugin paths | `export EZFBACKEND_HOME="$PWD"` |
| `EZFBACKEND_SHAREDLIBS`     | Dynamic-library extension used by the staging script                                   | `so` or `dylib`                 |
| `EZFBACKEND_LOGIN_REQUIRED` | `1` for `login_required`, `0` for `no_login_required`                                  | `1`                             |
| `EZFBACKEND_DOCKERIZED`     | `1` for `docker`, `0` for `without_docker`                                             | `0`                             |
| `EZFBACKEND_SWAGGERUI`      | `1` for `swagger`, `0` for `noswagger`                                                 | `1`                             |

When `EZFBACKEND_HOME` is absent, `getHomeDir()` falls back to an empty string. This produces relative or incorrect paths, so the variable should be set explicitly during both build and runtime.

### Runtime paths

```text
$EZFBACKEND_HOME/
└── deployment/
    ├── config.json
    ├── debug/
    │   └── plugins/
    │       ├── libProcessTracker.<ext>
    │       ├── libPanels.<ext>
    │       └── database/
    │           ├── MolgenDB/
    │           │   ├── libMolgenDB.<ext>
    │           │   ├── config.json
    │           │   └── database.ini
    │           └── Onkostar/
    │               ├── libOnkostar.<ext>
    │               ├── config.json
    │               └── database.ini
    └── release/
        └── plugins/                   # same layout for release
```

A debug binary loads from `deployment/debug/plugins`; a release binary loads from `deployment/release/plugins`. The main configuration is always loaded from `deployment/config.json`.

### Main configuration

Before building, copy the appropriate template to `Config/config.json`. `make.sh` then copies that file to `deployment/config.json`.

Templates in the project include:

```text
Config/config.json
Config/config_dev.json
Config/config_local.json
Config/config_local_test.json
Config/config_prod.json
Config/config_test.json
```

Important fields in the actual `MainConfig` schema:

| Field                         | Meaning                                                                                 |
| ----------------------------- | --------------------------------------------------------------------------------------- |
| `function_modules`            | Maps domain function names to domain plugins                                            |
| `allowedOrigins`              | CORS origin allowlist                                                                   |
| `servicelocation`             | Path relative to `EZFBACKEND_HOME`; `/version` executes `BackendSrv` from this location |
| `deploymentlocation`          | Deployment directory used for authentication/runtime data                               |
| `loglevel`                    | Logging level                                                                           |
| `domain`                      | Optional cookie domain                                                                  |
| `secureCookie`                | Session-cookie `Secure` attribute                                                       |
| `httpOnlyCookie`              | Session-cookie `HttpOnly` attribute                                                     |
| `cookieExpireSeconds`         | Cookie lifetime                                                                         |
| `baseUrlExtension`            | Data-API prefix, such as `/ezfBackend`                                                  |
| `oiidentitysource`            | Configured identity source                                                              |
| `oisidkey`                    | Claim/SID key                                                                           |
| `oisecretkeys`                | List of relevant secret claims or keys                                                  |
| `oiuserkeys`                  | User-claim mapping                                                                      |
| `oiusergroupkeys`             | Group-claim mapping                                                                     |
| `oildapconfigurationendpoint` | LDAP/identity configuration endpoint                                                    |
| `oikeycloakbase`              | Base URL of the OIDC/Keycloak provider                                                  |
| `oirealm`                     | Realm                                                                                   |
| `oiclientid`                  | OIDC client ID                                                                          |
| `oiclientsecret`              | OIDC client secret                                                                      |
| `oiredirectendpoint`          | Callback URL for `/redirect`                                                            |
| `oilogoutendpoint`            | Logout endpoint                                                                         |
| `oiauthendpoint`              | Authorization endpoint                                                                  |
| `oikeycloaktokenendpoint`     | OIDC-provider token endpoint                                                            |
| `oildaptokenendpoint`         | Token endpoint of the additional identity source                                        |
| `loginurl`                    | Login URL used by the frontend                                                          |
| `redirectafterlogin`          | Destination after login or logout                                                       |
| `systemuser`                  | Technical user in `no_login_required` mode                                              |

Safe, incomplete configuration excerpt:

```json
{
  "allowedOrigins": ["https://frontend.example.org"],
  "servicelocation": "/target/release/",
  "deploymentlocation": "deployment",
  "loglevel": "info",
  "domain": "example.org",
  "secureCookie": true,
  "httpOnlyCookie": true,
  "cookieExpireSeconds": 28800,
  "baseUrlExtension": "/ezfBackend",
  "oikeycloakbase": "https://identity.example.org",
  "oirealm": "example-realm",
  "oiclientid": "ezf-backend",
  "oiclientsecret": "<inject from a secret store>",
  "oiredirectendpoint": "https://api.example.org/redirect",
  "redirectafterlogin": "https://frontend.example.org/login-callback",
  "systemuser": "development-system-user"
}
```

This excerpt is **not complete** and cannot be used unchanged as a `MainConfig`. Start from one of the supplied templates and replace all sensitive values securely.

### Current function mapping

The supplied main configuration currently maps these operations to `ProcessTracker`:

```text
GetTemplateProcessList
GetFormListByProcessId
GetFormFieldsByFormId
GetRecursiveFormFieldsByFormId
GetFieldExtension
GetProcessListByPatientId
GetViewByProcessIdRowCount
GetViewByProcessId
PersistProcessForm
PersistRecursiveProcessForm
DatasetExporter
DatasetImporter
ProcessTemplateImporter
PersistAllPatientsForAnalysis
```

Keys must exactly match the names expected by `UseCases::Protocol` and `ProcessTracker`.

### Database configuration

Each database plugin has a `config.json` and a pipe-separated `database.ini`. `make.sh` copies both files into the selected profile directory. Typical `database.ini` keys contain a username, password, server, and database name.

> [!WARNING]
> These files must not contain production credentials in the repository, artifacts, or Docker build context. Provide them at runtime through a secret volume or an equivalent mechanism.

### Rocket configuration

The supplied `Rocket.toml` defines, among other values:

```toml
[global]
address = "0.0.0.0"
port = 8081
workers = 16
max_blocking = 512
keep_alive = 5

[default.limits]
string = "5 MiB"
```

It also contains a static `secret_key`. Do not reuse that value in production. Inject a unique, securely managed key for every environment.

## Build and quick start

### Recommended local development build

1. Open the repository root and set runtime variables:

   ```bash
   cd EZF-Backend
   export EZFBACKEND_HOME="$PWD"

   case "$(uname -s)" in
     Darwin) export EZFBACKEND_SHAREDLIBS=dylib ;;
     Linux)  export EZFBACKEND_SHAREDLIBS=so ;;
     *)      echo "Set the shared-library extension manually"; exit 1 ;;
   esac

   export EZFBACKEND_LOGIN_REQUIRED=0
   export EZFBACKEND_DOCKERIZED=0
   export EZFBACKEND_SWAGGERUI=1
   ```

2. Select a configuration, **replace every secret**, and store it as the build input:

   ```bash
   cp Config/config_local.json Config/config.json
   $EDITOR Config/config.json
   $EDITOR Plugins/Database/MolgenDB/config.json
   $EDITOR Plugins/Database/MolgenDB/database.ini
   ```

3. Make the scripts executable and build debug plus release:

   ```bash
   chmod +x set_enviro.sh make.sh run_make.sh run_make_dev.sh
   ./run_make_dev.sh
   ```

4. Start the release server:

   ```bash
   export EZFBACKEND_HOME="$PWD"
   ./target/release/BackendSrv
   ```

5. Run a basic check:

   ```bash
   curl --fail http://localhost:8081/ezfBackend/version
   ```

The `/version` endpoint internally runs the binary at `EZFBACKEND_HOME + servicelocation + BackendSrv` with `-V`. `servicelocation` must therefore match the actual binary location.

### Release build

```bash
export EZFBACKEND_HOME="$PWD"
export EZFBACKEND_SHAREDLIBS=so
export EZFBACKEND_LOGIN_REQUIRED=1
export EZFBACKEND_DOCKERIZED=1
export EZFBACKEND_SWAGGERUI=0

cp Config/config_prod.json Config/config.json
# Replace secrets and URLs securely.
./run_make.sh
```

`run_make.sh` builds release only and then removes large parts of Cargo's intermediate output. `run_make_dev.sh` builds both debug **and** release.

### What the build scripts do

```mermaid
flowchart TD
    Env[EZFBACKEND_* environment variables]
    Run[run_make.sh or run_make_dev.sh]
    Set[set_enviro.sh]
    Manifests["Cargo.toml files<br/>are modified"]
    Cargo["cargo build --workspace<br/>debug and/or release"]
    Target["target/{profile}<br/>binary and cdylib files"]
    Stage[make.sh staging]
    Deployment["deployment/{profile}/plugins<br/>plus deployment/config.json"]
    Runtime[BackendSrv at runtime]

    Env --> Run
    Run --> Set
    Set --> Manifests
    Manifests --> Cargo
    Cargo --> Target
    Target --> Stage
    Stage --> Deployment
    Deployment --> Runtime
```

`set_enviro.sh` does not merely pass temporary Cargo flags. It edits `Cargo.toml` files through `sed` and creates `.bak` files. In particular, it changes:

- the workspace/crate version,
- the `UserApi` default feature (`login_required` or `no_login_required`),
- the Swagger feature on the `BackendSrv` dependency,
- the first `Common` feature to `docker` or `without_docker`.

Review manifest changes after a build and reset them through version control where appropriate.

### Cargo build without staging

```bash
cargo build -p BackendSrv
cargo build -p BackendSrv --release
```

These commands compile the binary and its Rust dependencies, but they do not automatically build and place every `cdylib` plugin into the required deployment structure. Use the project scripts or an equivalent manual staging process for a complete runnable deployment.

> [!IMPORTANT]
> `BackendSrv` itself has **no** Cargo features named `swagger`, `login_required`, `docker`, or `db_mssql`. Commands such as `cargo build -p BackendSrv --features swagger,...` are invalid for the current manifest structure. Feature selection belongs to dependent crates and, in the supplied workflow, is changed through `set_enviro.sh`.

### Database feature selection

`Common` defines `db_mssql`, `db_mysql`, and `db_odbc`. In the current project, database features are hard-coded in several dependency declarations; the environment build scripts do not switch the database feature centrally. A different combination therefore requires consistent changes across the affected `Cargo.toml` files and testing of all plugin dependencies.

## Operation and CLI

With no administrative arguments, `BackendSrv` starts the API. Once an import, export, system-user, or connection-test argument is set, only that CLI operation is performed.

### Help and version

```bash
./target/release/BackendSrv --help
./target/release/BackendSrv --version
```

### Create or update the system user

```bash
./target/release/BackendSrv --sysuser
# Short form
./target/release/BackendSrv -u
```

### Test database connectivity

```bash
./target/release/BackendSrv --connect
# Short form
./target/release/BackendSrv -c
```

The current connection test checks the `MolgenDB` plugin configuration.

### Import JSON

One file or a comma-separated list:

```bash
./target/release/BackendSrv \
  --import './data/a.json,./data/b.json'
```

All JSON files in a directory:

```bash
./target/release/BackendSrv \
  --dir \
  --import ./data/import
```

Import process templates instead of process data:

```bash
./target/release/BackendSrv \
  --template \
  --import ./data/template.json
```

### Export JSON

```bash
./target/release/BackendSrv --export ./data/export
./target/release/BackendSrv --template --export ./data/template-export
```

### Exit codes

| Code | Meaning                                                |
| ---: | ------------------------------------------------------ |
|  `0` | Success                                                |
|  `1` | System user could not be resolved, created, or updated |
|  `2` | Import failed                                          |
|  `3` | Export failed                                          |
|  `4` | Database connection test failed                        |
|  `5` | Startup/configuration preparation failed               |
|  `6` | API failed to start or the API thread panicked         |

### Launcher scripts

- `BACKEND_LAUNCHER` starts the service through `cargo run --release -q` and manages a PID file.
- `DBACKEND_LAUNCHER` expects a prebuilt binary in the base directory defined by the script.
- `TERMINAL` and `DTERMINAL` manage tmux sessions for the respective launchers.

Review all paths in these scripts before using them in a target environment. Some stop paths use `kill -9`; production should use controlled signal and process management instead.

## REST API

### Base URLs

With the supplied main configuration:

```bash
ORIGIN='http://localhost:8081'
BASE_URL="$ORIGIN/ezfBackend"
```

Almost all domain endpoints are mounted below `baseUrlExtension`. In login mode, the browser-facing OIDC routes `/login`, `/redirect`, `/logout`, and `/isAuthenticated` are mounted at the server root instead.

### Important: nested `query` parameter

Many endpoints expect **one outer parameter** named `query`. Its value is itself a query string:

```text
?query=template=true&includeinactives=false
```

A robust `curl` call:

```bash
curl --get "$BASE_URL/getProcessListById" \
  --data-urlencode 'query=template=true&includeinactives=false'
```

Browsers, SDKs, and proxies must URL-encode the inner value so that `&includeinactives=false` is not interpreted as a second outer parameter.

### General and authentication endpoints

| Method | Path                           | Mode       | Description                                                                  |
| ------ | ------------------------------ | ---------- | ---------------------------------------------------------------------------- |
| `GET`  | `${BASE_URL}/version`          | both       | executes `BackendSrv -V` and returns its output                              |
| `GET`  | `${BASE_URL}/getLoginUrl`      | both       | returns the login URL; redirects to the configured frontend in no-login mode |
| `GET`  | `/login`                       | login only | starts the OIDC Authorization Code flow                                      |
| `GET`  | `/redirect?code=...&state=...` | login only | OIDC callback and token exchange                                             |
| `GET`  | `/isAuthenticated`             | login only | validates the session cookie                                                 |
| `GET`  | `${BASE_URL}/getLogoutUrl`     | login only | returns the configured provider logout URL                                   |
| `GET`  | `${BASE_URL}/getlogout`        | login only | removes the server-side session/cookie                                       |
| `GET`  | `/logout`                      | login only | redirects to the configured post-logout destination                          |

### Read endpoints

| Method | Path                          | Inner `query` value                                                                            |
| ------ | ----------------------------- | ---------------------------------------------------------------------------------------------- |
| `GET`  | `/getTableRowCount`           | `table=patients[&filter=<Base64 JSON>]`                                                        |
| `GET`  | `/getPatientList`             | `table=patients[&filter=<Base64 JSON>]`                                                        |
| `GET`  | `/getProcessListById`         | Templates: `template=true[&includeinactives=false]`; patient: `template=false&pid=<patientId>` |
| `GET`  | `/getProcessById`             | `template=<bool>&pid=<processId-or-processValueId>[&includeinactives=false]`                   |
| `GET`  | `/getFormById`                | `template=<bool>&pid=<processId-or-processValueId>&fid=<formId>[&includeinactives=false]`      |
| `GET`  | `/getRecursiveFormById`       | `pid=<processValueId>&fid=<formId>&pfvid=<parentFormValueId>[&cfvid=<childFormValueId>]`       |
| `GET`  | `/getFieldExtension`          | `formid=<formId>&fieldid=<fieldId>&optionnames=<names>[&formvalueid=<formValueId>]`            |
| `GET`  | `/getViewByProcessIdRowCount` | `table=patients&pid=<processId>[&filter=<Base64 JSON>]`                                        |
| `GET`  | `/getViewByProcessId`         | `table=patients&pid=<processId>[&filter=<Base64 JSON>]`                                        |

Append every path in this table to `${BASE_URL}`. For table-based operations, the current validation accepts only `patients`.

Source comments on `getFieldExtension` also mention older parameters such as `value` and `processValueId`. The active handler reads `formid`, `fieldid`, `optionnames`, and optional `formvalueid`; the table follows the executable implementation.

### Example calls

```bash
curl --get "$BASE_URL/getPatientList" \
  --data-urlencode 'query=table=patients'
```

```bash
curl --get "$BASE_URL/getProcessListById" \
  --data-urlencode 'query=template=false&pid=PATIENT_ID'
```

```bash
curl --get "$BASE_URL/getFormById" \
  --data-urlencode 'query=template=false&pid=PROCESS_VALUE_ID&fid=FORM_ID'
```

```bash
curl --get "$BASE_URL/getRecursiveFormById" \
  --data-urlencode 'query=pid=PROCESS_VALUE_ID&fid=FORM_ID&pfvid=PARENT_FORM_VALUE_ID'
```

```bash
curl --get "$BASE_URL/getFieldExtension" \
  --data-urlencode 'query=formid=FORM_ID&fieldid=FIELD_ID&optionnames=OPTION_A,OPTION_B'
```

In `login_required` mode, calls must include the session cookie created by the browser login.

### Session-scoped SNV load

`POST ${BASE_URL}/loadSnvData` loads SNVs for one or more patients into the
current session cache:

```json
{
  "patient_ids": [
    "11111111-1111-1111-1111-111111111111",
    "22222222-2222-2222-2222-222222222222"
  ]
}
```

The first version accepts unique patient IDs only. Until the UI supports an
explicit analysis choice, the backend uses the first analysis in stable ID
order for each patient and returns a
`TEMPORARY_ANALYSIS_AUTO_SELECTION` warning containing the selected analysis
ID. This is a technical workaround, not a clinical ranking.

If any requested patient has no analysis, the endpoint returns `200 OK` with
`status: "not_loaded"` and a descriptive `NO_ANALYSIS_FOUND` warning. Nothing
from that request is published and the previous session cache remains
unchanged. See [the SNV load API guide](docs/guides/snv-load-api.md) for the
complete response contract, generation semantics, cache lifetime, and reset
behavior.

### Persistence endpoints

| Method | Path                           | JSON body                                                                    |
| ------ | ------------------------------ | ---------------------------------------------------------------------------- |
| `POST` | `/persistLogFromUi`            | `LogFromUx` with `logObject`, `logLevel`, `element`, `action`, and `message` |
| `POST` | `/persistProcessTemplate`      | arbitrary JSON matching the expected process-template schema                 |
| `POST` | `/persistProcessForm`          | `WrapupProcess`                                                              |
| `POST` | `/persistRecursiveProcessForm` | `WrapupRecursiveProcess`                                                     |
| `POST` | `/persistPatient`              | `WrapupPatient`                                                              |

Append all paths to `${BASE_URL}`.

Minimal process-form wrapper:

```json
{
  "is_new": false,
  "process_value_id": "PROCESS_VALUE_ID",
  "patient_id": "PATIENT_ID",
  "process_id": "PROCESS_ID",
  "process_form": {
    "...": "complete Entities::Data::FormCore::Form object"
  }
}
```

Patient wrapper:

```json
{
  "is_new": true,
  "patient_core": {
    "...": "complete Entities::Data::PatientCore::PatientCore object"
  }
}
```

Example template upload:

```bash
curl --request POST "$BASE_URL/persistProcessTemplate" \
  --header 'Content-Type: application/json' \
  --data-binary @process-template.json
```

### Test/Swagger redirect routes

Every read operation also has a route with a `Test` suffix, such as `getProcessByIdTest`. These routes accept `testparams` and redirect to the actual endpoint. They mainly make complex query-string input usable in Swagger UI and should not be treated as separate domain APIs.

### Swagger and OpenAPI

With the `swagger` feature enabled, the UI is intended to be available below the API prefix:

```text
http://localhost:8081/ezfBackend/docs
```

It references the OpenAPI document as `../openapi.json`, normally resulting in:

```text
http://localhost:8081/ezfBackend/openapi.json
```

The exact mount follows `baseUrlExtension`; startup logs and Rocket's registered routes are authoritative if the prefix changes.

## OIDC authentication

### Login sequence

```mermaid
sequenceDiagram
    autonumber
    participant B as Browser
    participant API as EZF-Backend
    participant IdP as OIDC / Keycloak
    participant Token as Token endpoint

    B->>API: GET /login
    API-->>B: 303 redirect to authorization endpoint
    B->>IdP: Login and consent
    IdP-->>B: Redirect /redirect?code=...&state=authentication
    B->>API: GET /redirect
    API->>Token: Exchange authorization code for tokens
    Token-->>API: Access, ID, and optional refresh token
    API->>API: Read claims and resolve user/groups
    API-->>B: Session cookie using configured Secure/HttpOnly flags
    API-->>B: Redirect to redirectafterlogin
    B->>API: Domain request with session cookie
    API-->>B: Authorized JSON response
```

The generated session cookie currently uses `SameSite=Lax`; domain, `Secure`, `HttpOnly`, and expiry are taken from the main configuration.

In `no_login_required` mode, the configured `systemuser` is used instead of an authenticated user. This mode is intended only for controlled development or testing and must not be enabled accidentally in production.

Authorization checks requested resources and process context in addition to authentication. Claim names and group mappings are controlled by the `oi*` configuration fields.

## Plugin system

### Plugin contract

Domain and database plugins are built as `cdylib` libraries. Each library must export the `Instantiate` symbol and return an object implementing `IPlugin`. The lifecycle is:

1. Find the library using the platform-specific extension.
2. Resolve `Instantiate` through `libloading`.
3. Run `on_load()`.
4. Call `buildProtocol()` and `domainSetup()` for the requested operation.
5. Execute the operation through the plugin domain.
6. Run `on_unload()` before removal.

The plugin manager prevents duplicate loads by canonical path and assigns internal IDs starting at `0x00ff_ffff`.

### Available plugins

| Plugin           | Type     | Current role                                                                                           |
| ---------------- | -------- | ------------------------------------------------------------------------------------------------------ |
| `ProcessTracker` | Domain   | Implements the currently mapped process, form, view, import/export, and persistence functions          |
| `Panels`         | Domain   | Built and staged, but not assigned to any function in the current main configuration                   |
| `VariantFilter`  | Domain   | Owns validated SNV datasets and the atomic session-scoped in-memory load cache                          |
| `MolgenDB`       | Database | Microsoft SQL Server access; used by the current ProcessTracker protocols                              |
| `Onkostar`       | Database | MySQL access; available as a plugin but not the default target of the current ProcessTracker protocols |

### Adding a domain plugin

1. Create a workspace crate with `[lib] crate-type = ["cdylib"]`.
2. Implement `IPlugin` and the required `IDomain` logic.
3. Export the constructor through the supplied `declare_plugin!` macro.
4. Add the crate to the workspace members.
5. Extend `make.sh` or provide another staging process for the new library.
6. Map function names in `function_modules` to the exact plugin name.
7. Test debug/release loading and `on_unload()`.

Rust trait objects cross a dynamic-library boundary here, so host and plugins must be built with compatible toolchains, dependency resolution, and ABI assumptions. A single workspace build is the intended approach.

`make.sh` builds `VariantFilter` with its `dynamic_plugin` feature and stages
`libVariantFilter` next to the other domain plugins for both debug and release
deployments.

## Automation and helper scripts

### Loading test data

`00-load_data.sh` supports two modes:

```bash
# From the host: execute inside the hard-coded development container.
./00-load_data.sh

# Inside the container: create/update the system user and import docs/TestCases.
./00-load_data.sh -c
```

Without `-c`, the script currently uses the fixed container name `ezf-dev-backend-1`. With `-c`, it effectively runs `cargo run --release -q -- -u -d -i docs/TestCases`. Parameterize the container name and data path for each environment.

### Release/deployment helper

`01-deploy.sh` automates Git and release steps:

```text
-b <branch>                  optionally merge a branch before building
-v major|minor|patch|deploy  required version mode
-m <message>                 custom commit message
-c                           build/push a Docker image afterwards
```

The active flow runs `git pull`, an optional `git merge`, a version change in `run_make.sh`/`run_make_dev.sh`, the release build, `git commit`, and `git push`. It therefore modifies and publishes the current branch. Use it only with a clean working tree, protected branch rules, and manual review. The `-c` option selects the Docker target from the branch name.

### GitHub Actions

Two manually dispatched workflows are present under `.github/workflows/`:

- `Build_dev.yml` builds and pushes the development image for `linux/amd64` and `linux/arm64`; tags are `latest` and the commit SHA.
- `Build_prod.yml` builds and pushes the production image with the `latest` tag; without an explicit platform setting, it uses the GitHub runner platform.

Both workflows authenticate through GitHub's supplied `GITHUB_TOKEN`. Reproducible releases should also add immutable version/digest tags, provenance/SBOM generation, and an approval gate.

### Reverse proxy

The supplied `Caddyfile` matcher currently proxies only `POST /redirect` to port 8081. The Rocket OIDC callback route is implemented as `GET /redirect`. Correct this method mismatch before use and define the complete public routing, TLS, and forwarded-header policy.

## Docker

### Supplied Dockerfiles

| File                     | Login | Swagger | Configuration template                    |
| ------------------------ | ----: | ------: | ----------------------------------------- |
| `Docker/dockerfile_dev`  |   off |      on | `Config/config_dev.json`                  |
| `Docker/dockerfile_test` |    on |      on | currently `Config/config_local_test.json` |
| `Docker/dockerfile_prod` |    on |     off | `Config/config_prod.json`                 |

All images install, among other packages, `unixodbc`, build through `run_make.sh`, and clean the result with `Docker/Clean_container.sh`. The cleanup script reduces `/opt/ezf-backend` to the `BackendSrv` binary, `deployment`, `Rocket.toml`, `Cargo.toml`, the launchers, and `docs/TestCases`.

The Dockerfiles run `cargo update` before building. This can change dependency resolution even though a `Cargo.lock` exists. For reproducible images, remove that step and build against the reviewed lockfile with `--locked`.

> [!IMPORTANT]
> The default command in all three Dockerfiles is `tail -f /dev/null`. The backend therefore **does not start automatically** when the container starts. Launch it through an overridden `command`/`entrypoint`, `DTERMINAL`, `DBACKEND_LAUNCHER`, or the deployed binary directly.

Local build example:

```bash
docker build \
  --platform linux/amd64 \
  --file Docker/dockerfile_dev \
  --tag ezf-backend_dev:local \
  .
```

Direct-start example using the layout produced by `Clean_container.sh`:

```bash
docker run --rm \
  --publish 8081:8081 \
  --mount type=bind,src="$PWD/runtime-secrets",dst=/run/secrets,readonly \
  ezf-backend_dev:local \
  /opt/ezf-backend/BackendSrv
```

Adjust paths, configuration, and secret mounts to the actual image layout before using this command.

### Image build and GHCR

`Docker/Create_docker_image.sh` supports:

```text
-e dev|test|prod   Select environment; default: dev
-b                 Reuse an existing local image instead of building
-n                 Do not apply the latest tag
-u <username>      GitHub username
-t <token>         GitHub token
```

Example:

```bash
bash Docker/Create_docker_image.sh \
  -e dev \
  -u "$GITHUB_USER" \
  -t "$GITHUB_TOKEN"
```

The script builds for `linux/amd64` by default, tags the image with the workspace version, and pushes it to GHCR. Supply tokens only through a CI secret store or `--password-stdin`; never persist them in `Docker/ghcr.login`.

## Testing and quality assurance

### Recommended checks

```bash
cargo fmt --all --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Additionally, when installed:

```bash
cargo audit
cargo deny check
```

Some tests in `Infrastructure`, `UserApi`, `welds*`, and `odbc-rs` can run locally. Database, plugin, and authentication flows require a matching runtime configuration, staged shared libraries, reachable external systems, and sometimes test data.

### Useful integration tests

- Start both debug and release binaries and verify their respective plugin directories.
- Run `BackendSrv --connect` against an isolated test database.
- Check `/version`, patient listing, and at least one ProcessTracker operation.
- Test OIDC login, invalid `state`, expired sessions, and logout.
- Test CORS with allowed and disallowed origins.
- Exercise import/export with valid, invalid, and partially broken input.
- Test a missing plugin, wrong extension, missing `Instantiate`, and failed `on_load()`.
- Build login/no-login and Swagger/no-Swagger variants.

## Security

### Immediate actions for the supplied archive

The project contains or references several files that must be treated as secret-bearing:

```text
Rocket.toml
permission.sh
Config/*.json
Plugins/Database/*/config.json
Plugins/Database/*/database.ini
Docker/ghcr.login
docs/export_prod/
docs/keycloak/realm.json
.git/
log/
deployment/
```

Before sharing or deploying:

1. Revoke or rotate every potentially real OIDC, database, API, and registry credential.
2. Remove secrets from the current tree **and from Git history**.
3. Commit sanitized templates containing placeholders only.
4. Supply production values through a secret store, Kubernetes Secret, Docker Secret, CI variable, or a tightly restricted runtime mount.
5. Exclude generated logs, deployment binaries, database files, exports under `docs/export_prod`, realm exports, and the embedded `.git` directory from release archives. Review test and export data for personal information and anonymize it consistently.

### Additional hardening

- Keep `secureCookie=true` and `httpOnlyCookie=true` in HTTPS environments.
- Review and explicitly configure an appropriate `SameSite` policy.
- Restrict `allowedOrigins` to exact HTTPS origins in production.
- Use a unique Rocket `secret_key` for every environment.
- Fully validate OIDC signatures, issuer, audience, expiry, and not-before values.
- **Known security-critical finding:** The current Keycloak path uses `getKeycloakTokenData()` to Base64-decode the JWT payload and then checks audience/groups without cryptographically verifying the signature at that point. Before production use, replace this path with verified decoding against the provider public key or JWKS and add negative tests for tampered tokens.
- Never log complete access, ID, refresh, or authorization tokens.
- Prevent `no_login_required` production deployments through CI/deployment policy.
- Apply least privilege to database accounts and use separate accounts per environment.
- Make plugin directories writable only by the service account; sign libraries or verify hashes before deployment.
- Configure a reverse proxy, TLS, request limits, rate limits, and security headers.
- Integrate `cargo audit`, SBOM generation, and container scanning into CI.
- Minimize and encrypt personal or medical data in logs, test fixtures, and exports.

### Recommended ignore rules

In addition to the existing rules:

```gitignore
.env
.env.*
*.local
*.bak
.DS_Store
__MACOSX/
Docker/ghcr.login
Config/config.json
Config/config_local*.json
Config/config_prod.local.json
**/database.ini
**/database.local.ini
log/
deployment/
target/
*.zip
```

```dockerignore
.git
.github
.vscode
target
log
deployment
*.zip
*.bak
.DS_Store
__MACOSX
Docker/ghcr.login
Config/config.json
Config/config_local*.json
**/*.ini
```

Files already tracked by Git remain tracked despite `.gitignore`; remove them with `git rm --cached` and, where necessary, rewrite history.

## Troubleshooting

### `Preparing failed: correct main configuration is missing`

Check:

```bash
printf '%s\n' "$EZFBACKEND_HOME"
ls -l "$EZFBACKEND_HOME/deployment/config.json"
```

`deployment/config.json` must match the full `MainConfig` schema and contain a non-empty `function_modules` mapping.

### Plugin cannot be found

```bash
PROFILE=release   # or debug
find "$EZFBACKEND_HOME/deployment/$PROFILE/plugins" -maxdepth 3 -type f -print
```

Verify:

- does the profile match the binary?
- is the extension `.so`, `.dylib`, or `.dll` correct?
- is the domain plugin directly below `plugins/`?
- is the database plugin in the correct subdirectory?
- does the library export `Instantiate`?
- are all native dependencies available?

Linux diagnostics:

```bash
ldd deployment/release/plugins/libProcessTracker.so
ldd deployment/release/plugins/database/MolgenDB/libMolgenDB.so
```

macOS diagnostics:

```bash
otool -L deployment/release/plugins/libProcessTracker.dylib
```

### `/version` returns an error

The endpoint launches a separate process. Check:

```bash
jq -r '.servicelocation' deployment/config.json
ls -l "$EZFBACKEND_HOME/target/release/BackendSrv"
"$EZFBACKEND_HOME/target/release/BackendSrv" -V
```

`servicelocation` must include leading/trailing slashes so that the code's direct string concatenation produces a valid path.

### API is running but a route returns 404

- Check `baseUrlExtension` in `deployment/config.json`.
- Call data routes below `${baseUrlExtension}`.
- Call `/login`, `/redirect`, `/logout`, and `/isAuthenticated` at the root.
- Check feature selection and startup logs.

### Only part of a query is read

URL-encode the inner query value:

```bash
curl --get "$BASE_URL/getProcessById" \
  --data-urlencode 'query=template=false&pid=PROCESS_VALUE_ID'
```

### Login redirect loop or missing cookie

- Compare the provider redirect URI exactly with `oiredirectendpoint`.
- Check domain, HTTPS, `secureCookie`, and browser cookie rules.
- Synchronize system clocks on backend and provider.
- Verify realm, client ID, client secret, token endpoint, and claim mapping.
- Configure proxy headers and the public URL correctly at the reverse proxy.

### `make.sh` cannot move a library

- Set `EZFBACKEND_SHAREDLIBS` correctly.
- Ensure the whole workspace, including all `cdylib` crates, was built.
- Check the exact file name below `target/debug` or `target/release`.
- An earlier `mv` may already have removed the file from `target`; rebuild in that case.

### OIDC callback does not reach the backend

The supplied `Caddyfile` matches `POST /redirect`, while Rocket registers `GET /redirect`. Change the matcher to the actual GET method or proxy the callback path without a conflicting method filter.

### Docker container remains alive but port 8081 does not respond

This is expected with the default `CMD`: the container only runs `tail -f /dev/null`. Start the backend binary explicitly or change the image entrypoint.

## Development notes

- Rust naming conventions are intentionally non-idiomatic in parts of the existing code; many public types and JSON fields are compatibility-sensitive.
- Before changing a query name, review route documentation, `UriQueryKey`/`UriExtensionQueryKey`, and authorization parsing.
- New `MainConfig` fields require updates to every environment template.
- Changes to plugin interfaces require a coordinated rebuild of the host and every plugin.
- `make.sh` uses `mv` rather than `cp` for shared libraries, so staged files disappear from the profile's `target` root.
- `run_make.sh` deletes Cargo intermediate artifacts. For rapid local iteration, `run_make_dev.sh` or a targeted manual build is often more convenient.
- Additional Mermaid diagrams already exist in `docs/`, including sequences for the main flow, login, and logout.

## License

Workspace and crate metadata declare `MIT OR Apache-2.0`. However, a complete pair of corresponding license texts is not present at the supplied project root. Add `LICENSE-MIT` and `LICENSE-APACHE` before external distribution and verify the licensing requirements of embedded components, especially `odbc-rs` and `welds*`.

## Project contacts listed in crate metadata

- Anselm Hoppmann
- Georg Kohnke
- Frederik Voigt
- Jonas Gassenschmidt
