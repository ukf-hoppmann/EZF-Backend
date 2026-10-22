# TASK-010 – Notes: Paginierte Filter-API bereitstellen

## 2026-07-27 — Abgrenzung zur ersten Ausbaustufe

### Discussed
Ob Pagination Voraussetzung für die erste SNV-Filterausbaustufe ist.

### Decided
Pagination ist keine Voraussetzung für die erste Filterausbaustufe. Sie soll
später eine Filterauswertung einmal ausführen und deren vollständiges
Ergebnis getrennt und benutzerisoliert cachen. Dieser kurzlebige
Ergebnis-Snapshot wird durch Load-ID und Filterbeschreibung identifiziert; er
darf den unveränderlichen Rohdaten-Cache nicht mit einem „letzten Filter“
vermischen. Offset- oder Cursor-Pagination greift anschließend nur auf
diesen Snapshot zu.

### Open
Konkrete Pagination-Strategie (Offset vs. Cursor) noch nicht entschieden.
