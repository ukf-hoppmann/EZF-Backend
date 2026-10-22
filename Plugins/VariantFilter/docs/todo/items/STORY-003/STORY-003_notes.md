# STORY-003 – Notes: Stringente Gen-MOI-Prüfung vervollständigen

## 2026-07-27 — Platzhalterentscheidung

### Discussed
DOM, REC, COMP_HET sowie Index-only-, Duo- und Trio-Logik gehören bereits
zur erforderlichen Kernfilterung (`TASK-009`) und leiten sich aus Zygosität
und Familienkonstellation ab. Bis eine Gen-MOI-Quelle vorliegt, liefert die
vorbereitete Klasse immer `not_known`.

### Decided
Der normale Modus behält `not_known`-Treffer; der von Anfang an geplante
Stringent-Modus verwirft sie. Diese Story ersetzt später nur die stets
`not_known` liefernde Implementierung durch eine echte Prüfung.

### Open
Quelle, Gen-Schlüssel und Regeln für mehrere oder widersprüchliche MOIs sind
noch nicht festgelegt.

## 2026-09-25 — Erneute Codeprüfung

### Discussed
Ob der Platzhalter noch aktiv ist.

### Decided
Bestätigt: `Domain/moi.rs::gene_moi_status()` liefert weiterhin immer
`GeneMoiStatus::NotKnown`, mit explizitem Doc-Kommentar, dass dies bis
`STORY-003` so bleibt. `apply_gene_moi_gate()` weist im Stringent-Modus
entsprechend jeden Treffer ab (Test
`with_stringent_a_match_is_rejected_by_not_known_gene_moi`).

### Open
Keine neuen.
