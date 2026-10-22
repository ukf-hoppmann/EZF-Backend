# TASK-007 – Notes: Explizite Analyseauswahl in UI und API bereitstellen

## 2026-07-29 — Abgrenzung

### Discussed
Die erste SNV-Load-API erhält nur Patienten-IDs, weil die UI Analysen noch
nicht kennt. Sie wählt deshalb technisch stabil `analyses[0]` und weist
diesen Workaround einschließlich der gewählten Analyse-ID in jeder
erfolgreichen Antwort aus (`TASK-001`).

### Decided
Dieses Item ersetzt den Workaround später durch eine bewusste Auswahl: UI
ruft verfügbare Analysen eines Patienten ab, übermittelt Patient und Analyse
gemeinsam; das Backend weist Analysen zurück, die nicht über
`samples → sequences → seq_ana_maps` zum Patienten gehören.

### Open
Noch nicht begonnen.

## 2026-09-25 — Erneute Codeprüfung

### Discussed
Ob der Workaround im aktuellen Code noch aktiv ist.

### Decided
Bestätigt: `Application/load.rs::selection_warnings()` gibt weiterhin
`SnvLoadWarningCode::TemporaryAnalysisAutoSelection` aus; `LoadRequest`
(`Api/mod.rs`) enthält weiterhin nur `patient_ids: Vec<Uuid>`, keine
Analyse-Auswahl.

### Open
Keine neuen.
