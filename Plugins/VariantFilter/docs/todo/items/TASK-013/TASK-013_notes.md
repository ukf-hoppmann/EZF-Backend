# TASK-013 – Notes: Lokale MolgenDB-Testfixtures direkt laden

## 2026-07-28 — Umsetzung und Bestätigung

### Discussed
Der Loader ist ausschließlich für lokale Testdaten vorgesehen. Er validiert
zunächst alle ausgewählten JSON-Dateien, erzeugt anschließend einen atomaren
und idempotenten SQL-Import und verwendet einen technischen
Fixture-Benutzer für die verpflichtenden `created_by`-Beziehungen. Die
vorhandene Upload-Implementierung aus `molgendb-v2` diente nur als Referenz
für Tabellenabbildung und Wertkonvertierung.

### Decided
Erst- und Wiederholungsimport aller vier JSON-Fixtures einschließlich Edge
Cases wurden am 2026-07-28 erfolgreich gegen `ezf-dev-db-1` ausgeführt. Beide
Läufe ergaben unverändert vier Fixture-Patienten, vier Analysen, zwölf
intrinsische SNVs, fünfzehn SNV-Vorkommen, achtzehn Vorkommen insgesamt, 277
Annotationszuordnungen sowie je ein Fusions-, CNV- und Biomarker-Vorkommen;
die gemeinsame Variante blieb zwei Patienten und die Multi-Caller-Variante
zwei Caller-Vorkommen zugeordnet. Vom Projektinhaber am 2026-07-28 nach
erfolgreichem Erst- und Wiederholungsimport sowie vollständiger
automatisierter Verifikation bestätigt.

### Open
Keine.

## 2026-09-25 — Fundort bestätigt

### Discussed
Wo der Loader tatsächlich liegt, da er außerhalb des VariantFilter-Plugins
vermutet wurde.

### Decided
Bestätigt: `docs/TestCases/molgen/upload_test_fixtures.py` (Repo-Root von
EZF-Backend) mit Test `docs/TestCases/molgen/tests/test_molgen_fixture_upload.py`.

### Open
Keine.
