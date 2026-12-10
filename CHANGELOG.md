# Changelog

## Unreleased
- Extended ProcessTracker `FieldOption` with optional attribute objects containing `id`, `active` and `option_attribute`. Form reads, process-tree queries and dataset exports load all attribute rows from `field_option_attributes`; template persistence, recursive-form persistence and dataset import preserve supplied IDs and active flags, generate missing IDs, preserve attributes when omitted/null, and clear them for an explicit empty array. Attribute inputs are object-only; string-array compatibility is intentionally not supported.
- Added explicit CLI plugin-worker shutdown after operational commands, including error paths. Workers are unloaded in reverse registration order so domain plugins stop before the database provider; shutdown failures are logged and return a dedicated non-zero exit code when the operation itself succeeded.
- Added Phase 8 Linux-first enforced plugin worker sandbox profiles using Landlock and seccomp, with fail-closed startup, private temp directories, inherited-FD reduction, capability-set verification, syscall/egress policy reporting, and real-worker sandbox negative tests. CPU/memory cgroups, dedicated worker identity/user namespace, total temp quota, and DataSource destination-IP egress remain explicitly deployment-managed.
- Established `Plugins/PatientMaster` as the owner of patient-list, row-count, persistence, filtering, SQL, and patient-result mapping; removed the dormant legacy patient handlers from `UserApi`.
- Removed the process-global `MainConfigFactory`; startup returns `MainConfig` and passes it explicitly to CLI operations and `AppState`.
- Routed `PatientMaster` database access through the neutral plugin host-service capability while keeping patient SQL and mapping inside the domain plugin.
- Unified the migrated ProcessTracker and VariantFilter database adapters behind `Infrastructure::Datasource::DatabaseExecutor`, including rows-affected handling for dataset import.
- Migrated the ProcessTracker template-list REST read to a plugin-local application port and
  Molgen adapter backed by the domain-neutral `DatabaseContracts` capability; the legacy
  `PROCESSLISTTEMPLATES` dispatch remains temporarily available for compatibility calls.
- Migrated the patient-process-list REST read to the same neutral adapter boundary, replacing the
  string patient parameter and per-row timestamp lookup with one UUID-parameterized join; the
  legacy `PROCESSLISTBYPATIENTID` dispatch remains available for compatibility calls.
- Migrated the ProcessTracker process/form-list REST read to a typed template-or-process-value
  request and one neutral query that returns the process together with its ordered forms; the
  legacy `FORMLISTBYPROCESSID` dispatch remains available for compatibility calls.
- Migrated the ProcessTracker form-field REST read, including enum options, field options,
  persisted scalar values, and immediate child-form metadata, to ProcessTracker-owned SQL and
  neutral database requests; the legacy `FORMFIELDSBYFORMID` dispatch remains available for
  compatibility calls.
- Migrated the recursive ProcessTracker form-field REST read to a typed request and the existing
  ProcessTracker-owned form-field adapter, including parent/child form-value resolution and nested
  field population; the legacy `RECURSIVEFORMFIELDSBYFORMID` dispatch remains available for
  compatibility calls.
- Migrated the ProcessTracker field-extension REST read to a typed request and ProcessTracker-owned
  unique-value SQL with neutral result columns; the legacy `FIELDEXTENSION` dispatch remains
  available for compatibility calls.
- Migrated the ProcessTracker process-view row-count REST read to a typed request and
  ProcessTracker-owned filter compilation and SQL; process ID and filter JSON are now bound through
  `DatabaseContracts`, while the legacy `VIEWBYPROCESSIDROWCOUNT` dispatch remains available for
  compatibility calls.
- Migrated the ProcessTracker process-view REST read to a typed application port and a
  ProcessTracker-owned normalized query. Patient, form, field, value, and identifier rows are now
  assembled in the domain adapter instead of MolgenDB's dynamic pivot model; the legacy
  `VIEWBYPROCESSID` dispatch remains available for compatibility calls.
- Migrated dataset export to the ProcessTracker application boundary and a plugin-local Molgen
  adapter. `UserApi` now invokes the endpoint directly; dataset JSON generation and file writing
  no longer use MolgenDB's `DATASETEXPORTER` repository path.
- Dataset export reconstruction now includes recursive ChildForms, concrete FormValue
  relationships, enum/field options, and template-ID handling in ProcessTracker.
- Added a versioned endpoint-aware plugin contract (`InstantiateV2`) with framework-neutral REST endpoint manifests and handlers.
- Added a validated startup `PluginCatalog`; plugin-owned function mappings now come from manifests instead of `function_modules` in the main configuration.
- Moved ProcessTracker and VariantFilter REST functionality into their plugins while keeping Rocket startup, Keycloak/LDAP login, sessions, UMA authorization, CORS, OpenAPI publication and patient master-data routes in static `UserApi`.
- Fixed dynamic-library lifetime handling so each `libloading::Library` outlives its plugin object.
- Added fail-closed validation for duplicate/reserved routes, function collisions, body limits, media types and incompatible plugin contract versions.
- Added an atomic, session-scoped SNV load for one or more patients through
  `POST /loadSnvData`.
- Added the temporary deterministic `analyses[0]` selection with a descriptive
  warning containing the selected analysis ID.
- Added end-to-end load duration to loaded and non-loaded responses.
- Published the typed SNV load request, response, and HTTP errors in the
  existing Swagger/OpenAPI UI.
- Added the typed `POST /filterSnvData` endpoint for simple, complex/MOI, and
  custom SNV filtering, including a session-scoped filtered-result cache.
- Defined missing analyses as `200 OK` with `status: "not_loaded"` while
  preserving the previously published cache.
- Added the `VariantFilter` dynamic plugin with an unlimited in-memory cache,
  session-local generations, stale-load protection, and session cleanup.
- Added a read-only parameterized MolgenDB SNV reader without schema changes.
- Fixed the MolgenDB SNV reader so library test builds compile the same
  database hand-off as production builds.
