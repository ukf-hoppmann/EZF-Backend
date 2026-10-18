# TASK-002 – Spec: Dynamisches SNV-Rohdatenmodell definieren

## Was und warum

Ein internes Rohdatenmodell, das vollständige SNV-Daten, Patienten- und
Analysezuordnung sowie unbekannte Annotationen verlustfrei abbildet. Der
aktuelle MolgenDB-Upload wandelt alle Annotationen vor dem Speichern in
Strings um und serialisiert Listen kommasepariert; das Rohdatenmodell erhält
deshalb den gespeicherten Wert unverändert. `raw_data` bleibt die
autoritative, möglichst vollständige Repräsentation des Loads; die daraus
abgeleitete `variant_map` ist ein Filterindex und ersetzt die Rohdaten nicht.

## Schnittstellen / betroffene Dateien

- `Plugins/VariantFilter/src/Domain/raw_data.rs`: `SnvRawData`
  (datenbanknahe Records, typisierte Schlüssel), inkl. `simple_variants` mit
  `id`, `variant_id`, `reference_allele`, `alt_allele`, `variant_type`,
  `reference_allele_hash`, `alt_allele_hash`, `chromosome`,
  `start_position`, `end_position`, `created_at`, `changed_at`. Konkrete
  Vorkommen bewahren mindestens `analysis_specific_variant_id`,
  `variant_id`, `tool_id` und `analysis_id`.
- `Plugins/VariantFilter/src/Domain/variant_map.rs`: `SnvDataset` validiert
  die Records und erzeugt daraus die ID-basierte `VariantMap`.

Ein zentraler Transportvertrag, der MolgenDB-Leser, Cache oder REST-API
koppelt, wurde bewusst nicht hier, sondern erst mit `TASK-011`, `TASK-003`
bzw. `TASK-004` eingeführt, sobald deren tatsächlicher kleinster Umfang
feststand. Das bestehende Datenbankschema blieb unverändert.

## Verifikation

Aus der Spezifikation abgeleitete Rust-Tests decken vollständige Felder und
Beziehungen, Primär- und Fremdschlüssel, Rückführung jedes Map-Eintrags,
mehrere Patienten, Analysen und Caller je Variante, mehrere Werte je
Annotationname, bekannte und unbekannte Annotationstypen, Erhalt ungültig
interpretierbarer Rohwerte, Serialisierungs-Roundtrips, verwaiste Referenzen
und deterministischen Map-Neuaufbau ab. Der Harness-Runner verwendet
`cargo llvm-cov`, prüft mindestens 85 Prozent Line Coverage und exportiert
JUnit- sowie Cobertura-Evidenz. Die Implementierungsverifikation erreichte
99,64 Prozent Line Coverage für `Plugins/VariantFilter/src`. Am 2026-09-25
strukturell erneut bestätigt (`Domain/raw_data.rs`, `Domain/variant_map.rs`
weiterhin vorhanden), ohne erneute Coverage-Messung.
