# TASK-009 – Spec: SNV-Filterengine implementieren

## Was und warum

Die typisierten `FilterSettings`-Filter werden deterministisch und ohne
Mutation des Caches auf SNV-Rohdaten angewandt. Reine MOI-Regeln
(Zygositäts-Klassifikation inkl. LOH→HOM und `unk`, SNV-Matcher,
Index-only/Duo/Trio für DOM/REC/COMP_HET inkl. `paternalDiseaseKnown`/
`maternalDiseaseKnown`, sowie die Gen-MOI-Platzhalterklasse mit
Stringent-Gate) sind ohne jeden Bezug zu `Entities`/Cache/I-O gehalten.
Read-Depth- und Impact-Severity-Herleitung sind isoliert. Die Orchestrierung
reduziert zuerst mit Simple- und Custom-Filtern unter Nutzung des einmalig
gebauten Annotations-Index, wertet danach die Complex-/MOI-Prüfung auf dem
reduzierten Ergebnis aus und liefert eine auf die verbleibenden Varianten
getrimmte, referenziell gültige Teilmenge der Rohdatenform zurück.
`SnvCache` bzw. dessen `raw_data` und `variant_map` bleiben unverändert; eine
erfolgreiche Filterung ersetzt den `FilteredResultCache`-Eintrag der Session.

## Schnittstellen / betroffene Dateien

- `Plugins/VariantFilter/src/Domain/moi.rs` (27 Tests): MOI-Wahrheitstabelle
  inkl. Stringent/`not_known`.
- `Plugins/VariantFilter/src/Domain/derived.rs` (5 Tests): Read-Depth-/
  Impact-Herleitung.
- `Plugins/VariantFilter/src/Application/filter_engine/` (seit einem
  Refactor ein Modulverzeichnis statt einer Datei): `mod.rs::run_filter`
  bleibt der einzige Orchestrierungs-Einstiegspunkt;
  `comparators.rs`, `complex.rs`, `custom.rs`, `simple.rs`, `trim.rs` sind
  fokussierte Teilstufen (Annotations-Index/Vergleich, Complex-/MOI-Prüfung,
  Custom-Filter, Simple-Filter, Trimmen des Ergebnisses). Dies ist laut
  Modul-Dokumentationskommentar eine reine interne Zerlegung, keine
  Vertragsänderung — nicht unabhängig gegen den Stand vor dem Refactor
  gegendifft.

## Verifikation

Die Implementierungsverifikation deckte die MOI-Wahrheitstabelle, die
Read-Depth-/Impact-Herleitung und die Engine end-to-end ab (u. a. DOM/REC/
COMP_HET über Index-only/Duo/Trio, Simple-Filter-Reduktion,
Stringent-Ablehnung, unbekannter Index-/Elternpatient, aktiver
gnomAD-Filter, fehlende Read-Depth-Evidenz), mit 66 Tests im
Implementierungsstand-Commit; `cargo build --workspace` war fehlerfrei. Am
2026-09-25 bestätigt: `tests/filter/{comparators,complex,custom,simple,
pipeline}.rs` (45 Tests) plus 27+5 Domain-Tests sind vorhanden und wirken
intakt; die genaue 66er-Zahl wurde nicht erneut per `cargo test` gemessen.
