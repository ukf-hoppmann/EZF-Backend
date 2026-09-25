# TASK-012 – Notes: Inline-Tests im VariantFilter nach tests/ verschieben

## 2026-09-23 — Ausgangslage

### Discussed
Die meisten neuen Domain-/Application-Module (`moi.rs`, `filter_settings.rs`,
`derived.rs`, `filtered_cache.rs`) sowie `Api/mod.rs` haben ihre Tests inline
per `#[cfg(test)] mod tests` statt unter `tests/`. Das erschwert eine
einheitliche Übersicht und Ausführung aller VariantFilter-Tests an einem Ort.

### Decided
Ziel ist, dem bereits etablierten Muster in `tests/filter/` (ein
Test-Binary über `tests/filter/main.rs`, gemeinsame Fixtures in
`tests/filter/common.rs`) zu folgen. Tests, die `plugin.on_load()`
aufrufen, dürfen kein Binary teilen, solange die Logger-Registrierung nur
einmal pro Prozess erfolgen darf.

### Open
Für Tests privater Funktionen muss pro Fall entschieden werden, ob sie über
die öffentliche Schnittstelle testbar sind oder bewusst inline bleiben.

## 2026-09-25 — Übernahme in den VariantFilter-Backlog

### Discussed
Das Item lag zuvor als eigenständige Notiz in `EZF-Backend/docs/Anselm/Todo.md`
außerhalb des Claude-Harness-Backlogs.

### Decided
Übernommen als eigenständiger `TASK-012` ohne Parent, da reine
Testorganisation ohne fachliche Auswirkung. Testzahlen (27/15/5/4/1) wurden
gegen den aktuellen Code verifiziert und stimmen exakt.

### Open
Keine neuen.
