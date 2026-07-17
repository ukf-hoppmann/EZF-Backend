# EZF-Backend

`EZF-Backend` is a Rust workspace for a domain-specific backend service. The project provides a REST API for patient, process, form, and view data, supports plugin-based use cases, and can be built against different database backends.

The service consists of several crates that are built together as a workspace. The central entry point is `BackendSrv`; the HTTP endpoints are provided by `UserApi`.

---

## Contents

- [Features](#features)
- [Architecture](#architecture)
- [Project Structure](#project-structure)
- [Requirements](#requirements)
- [Configuration](#configuration)
- [Build](#build)
- [Running](#running)
- [CLI Usage](#cli-usage)
- [REST API](#rest-api)
- [Plugins](#plugins)
- [Docker](#docker)
- [Tests and Quality Assurance](#tests-and-quality-assurance)
- [Security](#security)
- [Troubleshooting](#troubleshooting)
- [Development Notes](#development-notes)
- [License](#license)
- [Maintainers](#maintainers)

---

## Features

- REST API based on Rocket
- Optional OpenAPI / Swagger support
- Optional mandatory login via an OIDC / Keycloak-like flow
- Patient, process, form, and view queries
- Persistence endpoints for process forms, recursive forms, patients, and process templates
- Plugin architecture for domain-specific functionality
- Database support through configurable features, for example MSSQL, MySQL, or ODBC
- Import and export of JSON files via CLI
- Deployment directory with dynamically loaded plugins
- CORS, cookie, and authentication configuration via JSON / Rocket configuration

---

## Architecture

The workspace is modular:

| Crate / Directory | Responsibility |
|---|---|
| `BackendSrv` | Binary entry point, CLI, REST API startup, import/export, database connection test |
| `UserApi` | REST API, authentication/request guards, OpenAPI/Swagger, API startup logic |
| `UseCases` | Application use cases and plugin integration |
| `Common` | Logging, networking, database utilities, JWT/auth helpers, general functions |
| `Entities` | Domain models, DTOs, repository interfaces, persistence/error types |
| `Infrastructure` | Configuration, data sources, handler construction, startup preparation |
| `Plugins/Panels` | Panel plugin |
| `Plugins/ProcessTracker` | Process/form logic and import/export functionality |
| `Plugins/Database/MolgenDB` | Database plugin for MolgenDB |
| `Plugins/Database/Onkostar` | Database plugin for Onkostar |
| `welds`, `welds-macros`, `welds-connections` | Internal/customized database and ORM components |
| `odbc-rs` | ODBC integration |

Recommended layering:

```text
REST API / CLI
    -> UserApi / BackendSrv
        -> UseCases
            -> Infrastructure
                -> Common / Entities
                    -> DB adapters / Plugins
```

---

## Project Structure

```text
EZF-Backend/
├── BackendSrv/                  # Binary crate / service entry point
├── UserApi/                     # Rocket REST API
├── Common/                      # shared utilities
├── Entities/                    # domain models and DTOs
├── Infrastructure/              # configuration and data sources
├── UseCases/                    # use-case layer
├── Plugins/
│   ├── Panels/
│   ├── ProcessTracker/
│   └── Database/
│       ├── MolgenDB/
│       └── Onkostar/
├── Config/                      # environment configurations
├── deployment/                  # runtime/deployment artifacts
├── Docker/                      # Dockerfiles and container scripts
├── Queries/                     # SQL helper scripts
├── docs/                        # diagrams, examples, test data
├── Rocket.toml                  # Rocket configuration
├── Cargo.toml                   # workspace configuration
└── Cargo.lock
```

---

## Requirements

### Local Environment

- Rust toolchain with support for Edition 2024
- Cargo
- OpenSSL / native TLS build dependencies if native TLS is used
- Database drivers matching the selected backend
- Optional: `unixODBC` / ODBC driver for ODBC builds
- Optional: Docker for container builds
- Optional: Caddy or another reverse proxy for local HTTPS / redirect setups

### Recommended Rust Tools

```bash
rustup update
rustup component add rustfmt clippy
cargo install cargo-audit
cargo install cargo-deny
```

---

## Configuration

The main configuration is located under `Config/`. Common files are:

```text
Config/config.json
Config/config_dev.json
Config/config_test.json
Config/config_prod.json
Config/config_local.json
```

At runtime, `Config/config.json` is typically used. For Docker or production builds, this file is often copied from an environment-specific template.

### Important Configuration Areas

| Key | Meaning |
|---|---|
| `function_modules` | Mapping of use cases to plugin modules |
| `allowedOrigins` | Allowed CORS origins |
| `servicelocation` | Path to the built backend binary |
| `deploymentlocation` | Deployment directory |
| `loglevel` | Log level |
| `domain` | Cookie/auth domain |
| `secureCookie` | Send cookie only over HTTPS |
| `httpOnlyCookie` | Make cookie inaccessible to JavaScript |
| `cookieExpireSeconds` | Session/cookie lifetime |
| `baseUrlExtension` | API base prefix, for example `/ezfBackend` |
| `systemuser` | Technical user for `no_login_required` mode |
| `oi*` | OIDC / Keycloak / token configuration |

### Example: Safe Configuration with Placeholders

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
  "oikeycloakbase": "https://keycloak.example.org",
  "oirealm": "my-realm",
  "oiclientid": "ezf-backend",
  "oiclientsecret": "${OIDC_CLIENT_SECRET}",
  "oiredirectendpoint": "https://api.example.org/redirect",
  "loginurl": "https://api.example.org/login",
  "redirectafterlogin": "https://frontend.example.org/loginCallback",
  "loginauthorizedclient": "https://api.example.org/authorizedclient",
  "systemuser": "system"
}
```

> Note: Secrets such as OIDC client secrets, database passwords, and registry tokens should not be stored in the repository. Use secret stores, environment variables, or non-versioned runtime configuration.

### Rocket Configuration

Rocket is configured through `Rocket.toml`. Relevant values include:

```toml
[global]
address = "0.0.0.0"
port = 8081
workers = 16
max_blocking = 512

[default.limits]
string = "5 MiB"
```

For production environments, set a dedicated `secret_key` per environment and do not store it in the repository.

---

## Build

### Standard Build

```bash
cargo build -p BackendSrv
```

### Release Build

```bash
cargo build -p BackendSrv --release
```

### Build with Explicit Features

The optimized project structure uses Cargo features for login, Swagger, Docker, and the selected database backend.

Recommended default:

```bash
cargo build -p BackendSrv --release \
  --features swagger,docker,db_mssql,login_required
```

Without mandatory login and without Swagger:

```bash
cargo build -p BackendSrv --release \
  --no-default-features \
  --features noswagger,docker,db_mssql,no_login_required
```

Local build without Docker context:

```bash
cargo build -p BackendSrv \
  --no-default-features \
  --features swagger,without_docker,db_mssql,login_required
```

ODBC build:

```bash
cargo build -p BackendSrv --release \
  --no-default-features \
  --features noswagger,docker,db_odbc,login_required
```

### Legacy Script Build

The project contains build scripts that evaluate environment variables:

```bash
export EZFBACKEND_HOME="$PWD"
export EZFBACKEND_SHAREDLIBS="so"      # Linux: so, macOS: dylib, Windows: dll
export EZFBACKEND_LOGIN_REQUIRED=1
export EZFBACKEND_DOCKERIZED=1
export EZFBACKEND_SWAGGERUI=1

./run_make.sh
```

For development builds:

```bash
./run_make_dev.sh
```

---

## Running

### Start the API Server

After a successful build:

```bash
cargo run -p BackendSrv --release
```

Or directly:

```bash
./target/release/BackendSrv
```

By default, Rocket listens on port `8081`, unless configured otherwise in `Rocket.toml`.

### Health / Version Check

```bash
curl http://localhost:8081/version
```

If `baseUrlExtension` is configured, the path may differ through the reverse proxy, for example:

```bash
curl https://localhost/ezfBackend/version
```

---

## CLI Usage

Besides the API server, `BackendSrv` supports administrative CLI operations.

### Show Help

```bash
cargo run -p BackendSrv -- --help
```

### Create or Update System User

```bash
cargo run -p BackendSrv --release -- --sysuser
```

Short form:

```bash
cargo run -p BackendSrv --release -- -u
```

### Test Database Connection

```bash
cargo run -p BackendSrv --release -- --connect
```

Short form:

```bash
cargo run -p BackendSrv --release -- -c
```

### Import JSON Files

Single file or comma-separated files:

```bash
cargo run -p BackendSrv --release -- --import ./data/template.json --template
```

Import a directory:

```bash
cargo run -p BackendSrv --release -- --dir --import ./data/templates --template
```

### Export JSON Files

```bash
cargo run -p BackendSrv --release -- --export ./export --template
```

### Exit Codes

| Code | Meaning |
|---:|---|
| `0` | Success |
| `1` | System user / user group error |
| `2` | Import error |
| `3` | Export error |
| `4` | Database connection test failed |
| `5` | Startup / configuration error |

---

## REST API

The API is provided by `UserApi`. Depending on the feature set, endpoints run with or without mandatory login.

### Auth / Session Endpoints

| Method | Path | Description |
|---|---|---|
| `GET` | `/login` | Starts OIDC / Keycloak login |
| `GET` | `/redirect` | Handles OIDC callback |
| `GET` | `/getLoginUrl` | Returns login URL or redirect |
| `GET` | `/getLogoutUrl` | Returns logout URL |
| `GET` | `/getlogout` | Server-side logout |
| `GET` | `/logout` | Redirect after logout |
| `GET` | `/authorizedclient/<firstname>/<lastname>` | Redirect to frontend after successful login |

### Query Endpoints

| Method | Path | Description |
|---|---|---|
| `GET` | `/version` | Backend version |
| `GET` | `/getTableRowCount?<query..>` | Row count for a supported table |
| `GET` | `/getPatientList?<query>` | Patient list |
| `GET` | `/getProcessListById?<query..>` | Process list by template flag or patient |
| `GET` | `/getProcessById?<query..>` | Process or process template by ID |
| `GET` | `/getFormById?<query..>` | Form by process/form ID |
| `GET` | `/getRecursiveFormById?<query..>` | Recursive form structure |
| `GET` | `/getFieldExtension?<query..>` | Field extensions |
| `GET` | `/getViewByProcessIdRowCount?<query..>` | Number of view rows for a process |
| `GET` | `/getViewByProcessId?<query..>` | View data for a process |

Examples:

```bash
curl 'http://localhost:8081/getPatientList?query=table=patients'
```

```bash
curl 'http://localhost:8081/getProcessListById?query=template=true&includeinactives=false'
```

```bash
curl 'http://localhost:8081/getProcessById?query=template=false&pid=<processValueId>'
```

```bash
curl 'http://localhost:8081/getFormById?query=template=false&pid=<processValueId>&fid=<formId>'
```

### Persistence Endpoints

| Method | Path | Body | Description |
|---|---|---|---|
| `POST` | `/persistLogFromUi` | `LogFromUx` | Persist UX/frontend log |
| `POST` | `/persistProcessTemplate` | JSON template | Import process template |
| `POST` | `/persistProcessForm` | `WrapupProcess` | Save process form |
| `POST` | `/persistRecursiveProcessForm` | `WrapupRecursiveProcess` | Save recursive child form |
| `POST` | `/persistPatient` | `WrapupPatient` | Save patient |

Example:

```bash
curl -X POST 'http://localhost:8081/persistProcessTemplate' \
  -H 'Content-Type: application/json' \
  --data-binary @process_template.json
```

### Swagger / OpenAPI

When built with the Swagger feature, `UserApi` exposes the OpenAPI documentation. The exact path depends on the `UserApi` startup configuration. Check the registered routes in the running service or the Rocket startup logs.

---

## Plugins

Plugins are mapped to domain operations through `function_modules` in the configuration.

Example mapping:

```json
{
  "function_modules": [
    [{ "key": "GetTemplateProcessList" }, "ProcessTracker"],
    [{ "key": "GetFieldExtension" }, "ProcessTracker"],
    [{ "key": "PersistProcessForm" }, "ProcessTracker"],
    [{ "key": "DatasetImporter" }, "ProcessTracker"],
    [{ "key": "DatasetExporter" }, "ProcessTracker"]
  ]
}
```

At runtime, deployment expects the compiled shared libraries under:

```text
deployment/<profile>/plugins/
deployment/<profile>/plugins/database/MolgenDB/
deployment/<profile>/plugins/database/Onkostar/
```

Depending on the operating system, the extension is:

| System | Extension |
|---|---|
| Linux | `.so` |
| macOS | `.dylib` |
| Windows | `.dll` |

---

## Docker

The project contains Dockerfiles for different environments:

```text
Docker/dockerfile_dev
Docker/dockerfile_test
Docker/dockerfile_prod
```

Example:

```bash
bash Docker/Create_docker_image.sh -e dev
```

Production:

```bash
bash Docker/Create_docker_image.sh -e prod
```

Before building a production image, remove secrets from the build context or inject them through Docker Secrets, Kubernetes Secrets, or CI/CD secret stores.

---

## Tests and Quality Assurance

Recommended local checks:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo check --workspace
cargo audit
cargo deny check
```

Feature-specific builds:

```bash
cargo check -p BackendSrv --no-default-features \
  --features swagger,without_docker,db_mssql,login_required
```

```bash
cargo check -p BackendSrv --no-default-features \
  --features noswagger,docker,db_mssql,no_login_required
```

```bash
cargo check -p BackendSrv --no-default-features \
  --features noswagger,docker,db_odbc,login_required
```

---

## Security

### Critical Rules

- Do not commit tokens, passwords, client secrets, or private keys.
- `Config/config_prod.json` should not contain real secrets.
- Plugin `database.ini` files should not be versioned if they contain credentials.
- `Docker/ghcr.login`, `.env`, `*.env`, `database.ini`, and local configs should be listed in `.gitignore` / `.dockerignore`.
- Production CORS origins must be strict. Do not allow `localhost` in production configuration.
- `Rocket.toml` should use a separate `secret_key` per environment.
- JWTs must be validated with signature, issuer, audience, `exp`, and `nbf` checks.
- Authorization / access tokens must not be logged in full.
- Session cookies should be `Secure`, `HttpOnly`, and have a reasonable expiration time.

### Recommended `.gitignore` Additions

```gitignore
.env
.env.*
*.local
Docker/ghcr.login
Config/config_local*.json
Config/config_prod.local.json
**/database.ini
**/database.local.ini
log/
target/
deployment/
*.bak
.DS_Store
__MACOSX/
```

### Recommended `.dockerignore` Additions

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
Config/config_local*.json
**/database.ini
**/database.local.ini
```

---

## Troubleshooting

### `BackendSrv` Does Not Start

Check:

```bash
cargo run -p BackendSrv --release -- --connect
```

Also verify:

- Does `Config/config.json` exist?
- Are `deploymentlocation` and `servicelocation` correct?
- Are the plugin libraries available in the expected deployment directory?
- Is `Rocket.toml` available in the working directory?

### Login Does Not Work

Check:

- `oikeycloakbase`
- `oirealm`
- `oiclientid`
- OIDC client secret from a secure secret source
- `oiredirectendpoint`
- `redirectafterlogin`
- Keycloak redirect URI
- Cookie domain and HTTPS setup

### CORS Errors in the Frontend

Check:

- `allowedOrigins`
- Protocol (`http` vs. `https`)
- Frontend port
- Reverse proxy headers
- Whether credentials/cookies are used

### Plugin Is Not Found

Check:

- Correct shared-library extension (`so`, `dylib`, `dll`)
- Path under `deployment/<profile>/plugins`
- `function_modules` mapping
- File permissions of plugin files

### ODBC / Database Connection Fails

Check:

- Installed ODBC drivers
- DSN / connection string
- Database firewall
- TLS / certificate requirements
- User/password secret
- Build feature selection

---

## Development Notes

- Prefer idiomatic Rust names for new functions (`snake_case`).
- Keep legacy CamelCase functions only as compatibility wrappers.
- Do not use `unwrap()` / `expect()` in production request, auth, or database code.
- Do not implement query parsing manually through `split('&')` / `split('=')`; use URL-decoding parsers.
- Do not leak strings into `&'static str`. Functions should usually accept `&str`.
- Avoid blocking I/O in async contexts or explicitly move it to `spawn_blocking`.
- Use internal Rust HTTP clients for external HTTP calls instead of shelling out to external commands.

---

## License

This project is licensed as `MIT OR Apache-2.0`.

---

## Maintainers

See the `Cargo.toml` files of the workspace crates.
