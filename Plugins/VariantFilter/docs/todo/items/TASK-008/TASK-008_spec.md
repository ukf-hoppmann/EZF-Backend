# TASK-008 – Spec: FilterSettings-Vertrag definieren

## Schnittstellen / betroffene Dateien

- `Plugins/VariantFilter/src/Entities/SnvFilter.rs` (164 Zeilen):
  `FilterSettings` (Zeile ~149), `SimpleFilterParameter`,
  `ComplexFilterParameter`, `CustomFilter`, plus Enums. Serialisierbar mit
  `JsonSchema` für Swagger — Feldnamen bleiben snake_case, konsistent mit dem
  bestehenden `SnvLoad.rs`-Vertrag (kein globales camelCase-Mapping im
  Projekt).
- `Plugins/VariantFilter/src/Application/filter_settings.rs` (524 Zeilen):
  `validate_filter_settings`/`FilterSettingsError` — Operator-/
  Wertanzahl-/Datentyp-Regeln, `maxFrequency`-Bereich, Spalten-Allowlist.
- `Plugins/VariantFilter/src/Application/filter_engine/mod.rs::
  known_custom_filter_columns` bildet die Custom-Filter-Spaltenliste zur
  Filterzeit aus dem geladenen Cache.

## Verifikation

15 Unit-Tests in `Application/filter_settings.rs` (`cargo test -p
VariantFilter`), inkl. aller Operator-/Wertanzahl-/Datentyp-Randfälle und der
`maxFrequency`-Grenzen. Am 2026-09-25 gegen den aktuellen Code bestätigt,
Pfad korrigiert (siehe Notes).
