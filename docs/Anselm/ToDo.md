# Project Backlog

This file is the authoritative record of concrete project work that has been
intentionally deferred, is being implemented, or awaits an explicit
project-owner decision. It uses backlog format version 2. Every item records its
own type, status, and relationships; document position and order do not
determine lifecycle or hierarchy.

## Work items

- `TASK-001` **Inline-Tests im VariantFilter nach tests/ verschieben**
  - Type: Task.
  - Status: Open.
  - Parent: None.
  - Created: 2026-09-23.
  - Area: VariantFilter.
  - Priority: Wichtig.
  - Dependencies: None.
  - Goal: All tests of the VariantFilter plugin live under `Plugins/VariantFilter/tests/`, so they can be found and run in one place.
  - Completion criteria: The inline test modules in `src/Domain/moi.rs` (27), `src/Application/filter_settings.rs` (15), `src/Domain/derived.rs` (5), `src/Application/filtered_cache.rs` (4), and `src/Api/mod.rs` (1) are moved to `tests/`; for tests of private functions it is documented whether they are now tested through the public interface or deliberately kept inline; test count and names match before and after; `cargo test -p VariantFilter` passes.
  - Current state: The filter tests already live in `tests/filter/` (one test binary via `tests/filter/main.rs`, shared fixtures in `tests/filter/common.rs`); that layout is the pattern to follow. Tests calling `plugin.on_load()` must not share a binary while logger registration is once per process.

- `TASK-002` **Toten Abbruchpfad in loadSnvData korrigieren**
  - Type: Task.
  - Status: Open.
  - Parent: None.
  - Created: 2026-09-23.
  - Area: VariantFilter.
  - Priority: Wichtig.
  - Dependencies: None.
  - Goal: When a selection has no `analysis_id`, the SNV load is aborted cleanly and a "not loaded" response is returned. Today `call_variant_filter_post_processing` in `Plugins/VariantFilter/src/Api/mod.rs` builds that response but discards it, and processing continues with the aborted load ticket.
  - Completion criteria: The path returns the "not loaded" response and no longer publishes the aborted load; a test in `Plugins/VariantFilter/tests/` covers the case.
