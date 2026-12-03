# ProcessDatasetContracts

`ProcessDatasetContracts` is an application-level integration contract in the EZF backend root workspace. It is shared by the backend Infrastructure adapter and whichever component provides the process-dataset capability.

This crate is deliberately outside `Plugin-Platform` and the nested `Plugin-SDK`. It contains no dependency on `PluginContracts`, `PluginHost`, a concrete plugin implementation, or backend composition. The generic Plugin-SDK therefore remains independent of process-dataset semantics, plugin names, and these API route bindings.

The contract currently defines:

- stable operation identifiers and route bindings for process dataset import/export;
- query parameter names and the logical contract version (`1`);
- wire-level numeric import/export response types (the use-case input models remain local to the provider);
- the existing Base64/JSON import payload codec; and
- validation of the optional version parameter, where omission remains compatible with version `1`.

The external HTTP behavior is intentionally unchanged: `GET /exportDataset` and `POST /importDataset` remain query-based and successful responses remain JSON numbers. Any future wire-incompatible change must be introduced as a new logical contract version and coordinated between the backend adapter and the capability provider.
