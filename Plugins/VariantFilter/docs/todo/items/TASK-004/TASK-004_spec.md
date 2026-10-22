# TASK-004 – Spec: Atomaren benutzerisolierten Load-Cache implementieren

## Was und warum

Ein In-Memory-Cache mit genau einem aktuellen, vollständig einem Benutzer
zugeordneten Load. Die Größe ist zunächst unbegrenzt; der serialisierte
Footprint wird vor Veröffentlichung ermittelt und zurückgegeben.

## Schnittstellen / betroffene Dateien

- `Plugins/VariantFilter/src/Application/cache.rs`: `SnvCacheStore` ist ein
  Trait (Zeile ~107) mit Begin/Publish/Abort/Read/Clear, unabhängig von der
  Speicherform; `InMemorySnvCache` (Zeile ~138) implementiert diesen Trait
  (`impl SnvCacheStore for InMemorySnvCache`). Genau ein veröffentlichter
  Datensatz pro opaquem Session-Schlüssel; Generationen erhöhen sich nur bei
  erfolgreicher Veröffentlichung; unbekannte, fremde oder überholte Tickets
  werden zurückgewiesen.

## Verifikation

Cache- und Plugin-Tests prüfen Generationen, abgebrochene Versuche,
Stale-Load-Schutz, Session-Isolation, atomare Rohdaten-/Map-Veröffentlichung
und Reset. Das vollständige Profil erreichte 87,25 Prozent für den
VariantFilter-Kern und 97,89 Prozent für die dynamische Plugin-Grenze. Am
2026-09-25 strukturell bestätigt (`Application/cache.rs` weiterhin
vorhanden), ohne erneute Coverage-Messung. Hinweis: Der in `TASK-001`
dokumentierte Abbruchpfad-Bug liegt im Aufrufer (`Api/mod.rs`), nicht im
Cache selbst — `abort_load`/`begin_load`/`publish_loaded` verhalten sich
korrekt, werden aber in einer bestimmten Fehlerkonstellation in falscher
Reihenfolge aufgerufen.
