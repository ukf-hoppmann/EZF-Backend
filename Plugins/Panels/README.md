# Panels plugin

[Deutsche Dokumentation](README_DE.md) · [Main documentation](../../README.md)

`Panels` is a small domain plugin for EZF-Backend. It does not define panel-specific business functions in the current source tree. Instead, it accepts an already constructed `Protocol`, asks `Infrastructure::BuildOperationHandler` for the matching operation, and delegates `IDomain::apply()` to that operation.

## Status

| Property                           | Value         |
| ---------------------------------- | ------------- |
| Cargo package                      | `Panels`      |
| Package version                    | `3.0.16`      |
| Plugin kind                        | domain plugin |
| Library type                       | Rust `cdylib` |
| Runtime name                       | `Panels`      |
| Plugin-specific configuration      | none          |
| Current `function_modules` mapping | none          |
| Staged by `make.sh`                | yes           |

The platform-specific output is normally `libPanels.so` on Linux, `libPanels.dylib` on macOS, or `Panels.dll` on Windows.

## Responsibilities

```mermaid
flowchart LR
    Caller[Caller with an existing Protocol]
    Plugin[Panels plugin]
    Builder[Infrastructure::BuildOperationHandler]
    Operation[IOperation]
    Response[IResponse]

    Caller -->|domainSetup(path, protocol)| Plugin
    Plugin --> Builder
    Builder --> Operation
    Caller -->|apply(user)| Plugin
    Plugin --> Operation
    Operation --> Response
```

The implementation provides:

- lifecycle handling through `on_load()` and `on_unload()`;
- dynamic downcasting through `IDynamic`;
- cloning of the current operation through `IOperation::to_op_box()`;
- protocol-to-operation setup through `BuildOperationHandler`;
- response delegation through `IDomain::apply()`.

`CreatePlugin()` calls `prepareStartup()` and exports the required `Instantiate` symbol through `declare_plugin!`.

## Activation and routing

`Panels` is built and staged, but none of the checked-in main configurations map a function to it. This is intentional in the current project state.

The generic plugin dispatch path calls `IPlugin::buildProtocol(function, params)` before `domainSetup()`. `Panels` does **not** override `buildProtocol`; the trait default is `unimplemented!()`. Adding a `function_modules` entry for `Panels` without first implementing a protocol factory would therefore panic at runtime.

To make the plugin routable through the normal REST/domain path:

1. define the supported function enum or parsing rules;
2. implement `buildProtocol()` for `Panels`;
3. map the function names to `Panels` in the selected main configuration;
4. add request/response tests for every new function;
5. verify loading and execution in both debug and release staging layouts.

## Build and staging

Build only this plugin:

```bash
cargo build -p Panels
cargo build -p Panels --release
```

The repository staging script expects the library at:

```text
target/debug/libPanels.<ext>
target/release/libPanels.<ext>
```

and moves it to:

```text
deployment/debug/plugins/libPanels.<ext>
deployment/release/plugins/libPanels.<ext>
```

The host scans the selected plugin directory for all platform libraries and resolves the exported `Instantiate` symbol.

## Testing

No dedicated `Panels` test module exists in the uploaded source tree. At minimum, add tests for:

- lifecycle transitions;
- operation cloning;
- behavior before `domainSetup()`;
- every future `buildProtocol()` mapping;
- loading the compiled dynamic library through `PluginManager`.

A workspace-level check is still useful:

```bash
cargo test -p Panels
cargo check -p Panels --all-targets
```

## Known limitations and safety notes

- `apply()` returns a generic error when no operation has been configured.
- `Send` and `Sync` are implemented manually with `unsafe`; this assertion is not justified by an internal synchronization mechanism in the plugin itself.
- Rust trait objects crossing a dynamic-library boundary do not provide a stable compiler-independent ABI. Build the host and plugin with the same toolchain and dependency graph.
- The current `PluginManager` stores only the boxed plugin object, not the `libloading::Library` handle. The library can therefore be unloaded while trait-object code is still referenced. Fix the loader before treating dynamic plugin lifetime management as production-safe.

## Source layout

```text
Plugins/Panels/
├── Cargo.toml
├── build.rs
└── src/
    └── lib.rs
```

## Related documentation

- [EZF-Backend plugin system](../../README.md#plugin-system)
- [ProcessTracker plugin](../ProcessTracker/README.md)
- [VariantFilter plugin](../VariantFilter/README.md)
