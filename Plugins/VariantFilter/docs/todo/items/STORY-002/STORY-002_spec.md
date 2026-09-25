# STORY-002 – Spec: Gecachte SNVs filtern und tabellarisch bereitstellen

## Was und warum

`TASK-008` und `TASK-009` sind die tragenden Teile dieser Story (siehe dort).
Die zusätzliche Cache-Schicht (`FilteredResultCache`) folgt demselben
Session-/Owner-Muster wie der bestehende Lade-Cache und wird bei jeder
erfolgreichen Filterung atomar unter dem Session-Schlüssel ersetzt.

## Schnittstellen / betroffene Dateien

- `Plugins/VariantFilter/src/Application/filtered_cache.rs`: `FilteredResultCache`.
- `Plugins/VariantFilter/src/Api/mod.rs`: `POST /filterSnvData` ruft direkt
  in `Application::filter_engine::run_filter` — ohne den älteren internen
  Protocol/`IOperation`-Umweg von `LoadSnvData`/`GetSnvCache` zu benötigen, da
  dieser Umweg eine Implementierungsentscheidung der beiden älteren
  Endpunkte war, keine Vorgabe des dynamischen REST-Vertrags. Dadurch waren
  für diese Story keine Änderungen an `Entities`/`UseCases` nötig.

## Verifikation

Der Implementierungsstand lief mit 66 Unit-Tests inklusive 14
End-to-End-Tests der Filter-Engine gegen selbstgebaute Patienten-/
Varianten-Fixtures sowie den bestehenden Integrationstests durch, plus vier
lokale Impact-Severity-Regressionstests. Zwei umgebungsbedingte
Testfehlschläge (`plugin.on_load()` in `tests/process_tracker_redesign.rs`,
mangels lokaler DB/Config) bestanden unverändert bereits auf dem unberührten
Hauptzweig und wurden nicht durch diese Änderung verursacht. Am 2026-09-25
strukturell bestätigt: `tests/filter/{comparators,complex,custom,simple,
pipeline}.rs` (45 Tests) plus Domain-interne Tests (`moi.rs` 27,
`derived.rs` 5) decken die Filter-Engine weiterhin ab.
