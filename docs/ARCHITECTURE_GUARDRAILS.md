# Architecture guardrails and regression tests

This document records the dependency rules of the EZF backend. They are checked against the Cargo manifests by `BackendSrv/tests/architecture_boundaries.rs`.

## Required dependency directions

| Component | May depend on | Must not depend on |
|---|---|---|
| `BackendSrv` | `UserApi`, `Infrastructure`, `UseCases`, `PluginHost`, `ApplicationConfig` | concrete Domain or DataSource plugins |
| `UserApi` | `PluginHost`, plugin/runtime contracts, `UseCases`, `ApplicationConfig` | `BackendSrv`, runtime `Infrastructure`, concrete plugin implementations |
| `Infrastructure` | `PluginHost`, SDK/Database contracts, `UseCases`, `ApplicationConfig` | concrete Domain or DataSource plugins |
| `UseCases` | domain-neutral application and serialization libraries | API, infrastructure, host or plugin implementations |
| Domain plugins | `PluginContracts`, `DatabaseContracts`, `FilterContracts` and general-purpose libraries | backend core, `UserApi`, `Infrastructure`, `UseCases`, concrete DataSource plugins |
| DataSource plugins | `DatabaseContracts`, `PluginContracts` and concrete driver/ORM libraries | backend core, `PluginHost`, Domain plugins and other plugin implementations |
| Plugin Platform | SDK contracts and technical runtime libraries | backend layers and concrete EZF Domain plugins |

`BackendSrv` is the composition root. Concrete plugin implementations are connected at runtime through the plugin catalog, not through static Cargo dependencies.

## Workspace rules

- `ApplicationConfig` is an explicit member of the root Cargo workspace.
- `Plugin-Platform` and its nested `Plugin-SDK` retain their own Cargo workspaces.
- `Common`, `Entities`, `Plugins/Panels` and `Plugins/Database/Onkostar` are historical, inactive crate structures. Their empty or orphaned Cargo manifests are not maintained.
- The vendored `welds` crates remain in the root workspace because the active `MolgenDB` plugin and Infrastructure tests use them.
- `odbc-rs` is temporarily retained as a standalone historical vendor tree, but it is not a member of the active root workspace and no active crate depends on it.

## Running the tests

Focused architecture check:

```bash
cargo test -p BackendSrv --test architecture_boundaries
```

All root-workspace tests, including the architecture check:

```bash
cargo test --workspace
```

The checks inspect normal Cargo dependencies. Test-only dependencies are considered separately from runtime layering so that, for example, an integration-test dependency does not imply a production dependency direction.
