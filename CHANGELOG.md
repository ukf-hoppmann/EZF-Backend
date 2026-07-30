# Changelog

## Unreleased

- Added an atomic, session-scoped SNV load for one or more patients through
  `POST /loadSnvData`.
- Added the temporary deterministic `analyses[0]` selection with a descriptive
  warning containing the selected analysis ID.
- Added end-to-end load duration to loaded and non-loaded responses.
- Published the typed SNV load request, response, and HTTP errors in the
  existing Swagger/OpenAPI UI.
- Defined missing analyses as `200 OK` with `status: "not_loaded"` while
  preserving the previously published cache.
- Added the `VariantFilter` dynamic plugin with an unlimited in-memory cache,
  session-local generations, stale-load protection, and session cleanup.
- Added a read-only parameterized MolgenDB SNV reader without schema changes.
- Fixed the MolgenDB SNV reader so library test builds compile the same
  database hand-off as production builds.
