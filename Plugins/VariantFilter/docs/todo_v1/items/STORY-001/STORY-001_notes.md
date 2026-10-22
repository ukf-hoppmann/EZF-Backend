# STORY-001 – Notes: SNV-Rohdaten benutzerbezogen laden und cachen

## 2026-07-29 — Verifikation des vollständigen Standardprofils

### Discussed
Ob der Load-/Cache-Pfad (Rohdatenmodell, Cache-Generationen, Stale-Load-Schutz,
Session-Isolation, MolgenDB-Mapping, dynamische Plugin-Grenze, beide
UserApi-Featuremodi) end-to-end verifiziert ist.

### Decided
Das vollständige Standardprofil `20260729T141550484438Z_default_nogit` bestand
mit 19 von 19 Harness-Tests. Damit gilt die Story als implementiert und
verifiziert; sie wartet auf die Bestätigung des Projektinhabers.

### Open
Keine.

## 2026-09-25 — Erneute Codeprüfung

### Discussed
Ob die Implementierung im aktuellen Checkout noch dem verifizierten Stand
entspricht.

### Decided
Bestätigt: Load → Normalisierung → Dataset → Cache ist weiterhin end-to-end
vorhanden (`Application/snvloader.rs`, `Application/load.rs`,
`Domain/raw_data.rs`, `Domain/variant_map.rs`, `Application/cache.rs`).
Testdateien `tests/snv_load.rs`, `tests/snv_raw_data.rs`, `tests/snv_cache.rs`,
`tests/plugin_load.rs` sind vorhanden und wirken intakt; die genaue
Testanzahl wurde nicht erneut per `cargo test` gemessen.

Dabei wurde außerdem ein realer Bug im Abbruchpfad bei fehlender Analyse
gefunden (`Api/mod.rs::call_variant_filter_post_processing`, siehe `TASK-001`
Notes): die dort spezifizierte Aussage „fehlgeschlagene oder überholte Loads
überschreiben keinen gültigen Cache“ ist zwar durch `abort_load` weiterhin
sichergestellt, aber die Funktion läuft nach dem Abbruch fälschlich weiter
statt die `not_loaded`-Antwort zurückzugeben. Als `TASK-006` aufgenommen und
als „Required for parent: Yes“ mit `STORY-001` verknüpft.

### Open
Die Story bleibt „In progress“, bis `TASK-006` abgeschlossen ist.
