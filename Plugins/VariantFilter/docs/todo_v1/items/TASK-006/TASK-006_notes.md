# TASK-006 – Notes: Toten Abbruchpfad in loadSnvData korrigieren

## 2026-09-23 — Fund

### Discussed
In `Plugins/VariantFilter/src/Api/mod.rs::call_variant_filter_post_processing`
wird bei mindestens einer Auswahl ohne `analysis_id` zwar
`Application::load::build_not_loaded_response(&command)` aufgerufen und das
Ergebnis in `response.duration_ms` geschrieben, aber die Funktion kehrt an
dieser Stelle nicht zurück. Die lokale Variable `response` wird anschließend
nicht mehr verwendet (Shadowing durch die spätere `let mut response =
publish_loaded(...)`-Zuweisung). Die Verarbeitung läuft stattdessen mit dem
Load-Ticket weiter, das durch `cache.abort_load(&command.ticket)` bereits
verworfen wurde.

### Decided
Der Pfad muss nach dem Bauen der „not loaded“-Antwort sofort zurückkehren,
statt weiterzulaufen.

### Open
Ob `publish_loaded` mit einem bereits abgebrochenen Ticket aktuell einen
Fehler wirft (und der API-Aufruf dadurch fälschlich als technischer Fehler
statt als fachliches `not_loaded` erscheint) oder ob es zusätzlich ein
zweites Problem in `publish_loaded`/`abort_load` gibt, ist beim Beheben zu
prüfen.

## 2026-09-25 — Übernahme in den VariantFilter-Backlog

### Discussed
Das Item lag zuvor als eigenständige Notiz in `EZF-Backend/docs/Anselm/Todo.md`
außerhalb des Claude-Harness-Backlogs. Der Fund wurde beim Erstellen dieses
Backlog-Eintrags unabhängig am 2026-09-25 in `Api/mod.rs:355-395` erneut
bestätigt (siehe auch `TASK-001`, `TASK-005` Notes/Spec).

### Decided
Übernommen als `TASK-006` unter `STORY-001` (required, da die spezifizierte
`not_loaded`-Atomarität aus `TASK-001` Teil des Story-Ziels ist), abhängig
von `TASK-005`. `STORY-001` und `TASK-005` wurden deshalb von „Awaiting
confirmation“ auf „In progress“ zurückgesetzt.

### Open
Keine neuen.
