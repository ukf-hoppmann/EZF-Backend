# TASK-001 – Notes: SNV-Ladeumfang und Analyseauswahl spezifizieren

## 2026-07-27 — Erste Spezifikation

### Discussed
Genaue Datenbankauswahl und Fehlerverhalten für den patientenbezogenen
SNV-Load. Das relevante genetische Schema der laufenden Entwicklungsdatenbank
wurde mit dem SQLAlchemy-Modell aus `molgendb-v2` verglichen: Tabellen,
Spalten, Fremdschlüssel, fachliche Unique- und Check-Constraints stimmen für
den vorgesehenen SNV-Ladepfad überein. Eigene Leseindizes für mehrere
rückwärts durchlaufene Fremdschlüsselpfade fehlen. Die Entwicklungsdatenbank
enthielt zu diesem Zeitpunkt noch keine Analysen oder Varianten.

### Decided
Der erste API-Vertrag erhält eine Liste eindeutiger Patienten-IDs, weil die UI
noch keine Analyseauswahl kennt. Für jeden Patienten werden die zugehörigen
Analysen in technisch stabiler Reihenfolge geladen und `analyses[0]`
verwendet. Diese Auswahl ist kein fachliches Ranking und wird als
beschreibende Workaround-Warnung an die UI zurückgegeben. Doppelte
Patientenangaben sind ungültig. Version 1 lädt ausschließlich SNVs.

### Open
Wie mit fehlender Analyse für mindestens einen Patienten umzugehen ist, war
zu diesem Zeitpunkt noch nicht final entschieden (siehe 2026-07-29).

## 2026-07-29 — Reopened: Fehlerverhalten bei fehlender Analyse

### Discussed
Der Projektinhaber hatte die ursprüngliche Spezifikation fachlich bestätigt,
öffnete sie aber wegen des ausdrücklich als temporär gekennzeichneten
`analyses[0]`-Workarounds erneut, um das Verhalten bei fehlender Analyse zu
klären.

### Decided
Wird für mindestens einen Patienten keine Analyse gefunden, wird der gesamte
Mehrpatienten-Load nicht veröffentlicht, ein vorhandener Cache bleibt
unverändert, und die API antwortet fachlich erfolgreich mit
`status: "not_loaded"` sowie einer beschreibenden Warnung.

### Open
Sobald die UI Analysen darstellen kann, muss sie Patient und Analyse
gemeinsam auswählen (`TASK-007`); mehrere Analysen desselben Patienten in
einem Load bleiben vorerst außerhalb des API-Vertrags, werden vom
Rohdatenmodell aber nicht grundsätzlich ausgeschlossen.

## 2026-09-25 — Erneute Codeprüfung

### Discussed
Ob `analyses[0]` und das `not_loaded`-Verhalten im aktuellen Code noch wie
spezifiziert umgesetzt sind.

### Decided
Bestätigt: `Application/load.rs::selection_warnings()` gibt weiterhin die
`SnvLoadWarningCode::TemporaryAnalysisAutoSelection`-Warnung aus; die
Auswahl erfolgt über `ORDER BY a.id` in
`Plugins/Database/MolgenDB/sqlscripts/read/genetics/snvLoadedResultData.sql`.
`Application/snvloader.rs::normalize_snv_payload()` liefert `raw_data: None`
bei fehlender Auswahl, `Api/mod.rs::call_variant_filter_post_processing()`
bricht den Cache-Load dann ab und liefert `not_loaded`. Item bleibt zu Recht
`Awaiting confirmation` mit offenem `TASK-007`.

### Open
Keine neuen.
