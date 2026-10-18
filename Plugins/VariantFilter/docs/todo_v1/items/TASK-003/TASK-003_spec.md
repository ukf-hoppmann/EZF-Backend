# TASK-003 – Spec: SNV-Rohdaten aus MolgenDB extrahieren

## Was und warum

Die spezifizierten SNV-Rohdaten einschließlich dynamischer Annotationen für
die ausgewählten Patienten werden ausschließlich lesend aus MolgenDB
extrahiert und in das interne Modell (`TASK-002`) überführt. Die Implementierung
folgt der bestehenden Rust-Schichtung des MolgenDB-Plugins: typisierte
Protokoll- und Request-Auswahl, Dispatch des Ladefalls, eigener
Data-Access-Zugriff, interne DB-Modelle und Rückgabe über ein geeignetes
Repository bzw. eine geeignete Response.

## Schnittstellen / betroffene Dateien

Ursprünglich als eigener `SnvReader`-Baustein geplant; im aktuellen Code
liegt diese Verantwortung stattdessen in:

- `Plugins/VariantFilter/src/Application/source.rs::MolgenSnvSource`
  (implementiert `SnvLoadSource::load()`, ruft
  `UseCases::apply_patient_manager` mit `KindOfUserFunction::SNVLOAD` auf).
- `Plugins/VariantFilter/src/Application/snvloader.rs::normalize_snv_payload()`
  normalisiert das Ergebnis in die ID-basierten Collections des Rohdatenmodells.

Der zugehörige SQL-Vertrag liegt bei
`Plugins/Database/MolgenDB/sqlscripts/read/genetics/snvLoadedResultData.sql`
(begrenzte, dokumentierte Abweichung: kein separates SQL-Asset für diesen
Change freigegeben). Schema und bestehende SQL-Assets bleiben unverändert.

## Verifikation

Sieben MolgenDB-Reader-Tests prüfen Auswahl, Mehrpatienten-Daten,
Identitäten, Annotationen, Hash-Konvertierung und Fehlerfälle. Im
vollständigen Standardprofil wurden 135 von 163 Reader-Zeilen abgedeckt
(82,82 Prozent). Am 2026-09-25 wurde bestätigt, dass die Extraktion
funktional vorhanden und getestet ist; die Benennung „SnvReader“ aus der
ursprünglichen Spezifikation existiert im Code nicht mehr — sie wurde durch
`MolgenSnvSource` + `normalize_snv_payload` ersetzt (Rename/Refactor, keine
fachliche Änderung). Coverage-Zahlen wurden nicht erneut gemessen.
