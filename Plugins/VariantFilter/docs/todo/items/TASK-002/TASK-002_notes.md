# TASK-002 – Notes: Dynamisches SNV-Rohdatenmodell definieren

## 2026-07-27 — Modellentscheidungen

### Discussed
Wie SNVs, Vorkommen und dynamische Annotationen verlustfrei und
rückführbar abgebildet werden können, ohne das bestehende MolgenDB-Schema
anzupassen.

### Decided
Das bestehende MolgenDB-Schema wird für diese Funktionalität nicht
angepasst; keine Migrationen, DDL-Änderungen, neuen Tabellen, Spalten,
Constraints oder Indizes sind Teil dieses Vorhabens. Die Rust-Strukturen
lehnen sich eng an Tabellen, Primär-/Fremdschlüssel, Nullbarkeit und
Datentypen von `molgendb-v2` an. Autoritative tabellenähnliche Collections
werden als `HashMap<Uuid, Record>` gehalten, zusammengesetzte Primärschlüssel
über einen typisierten zusammengesetzten Schlüssel. `Vec` wird nur für
geordnete oder mehrfach vorkommende Beziehungen verwendet, nie als
autoritative Identitätstabelle. Annotationen werden als
`Map<String, Vec<AnnotationValue>>` abgebildet; das Typmapping deckt zunächst
`zygosity`, Read Counts und die bekannten `is_*`-Annotationen ab, alles
andere bleibt String-interpretierbar mit erhaltenem Rohwert. Die
Cache-Struktur besteht aus `raw_data` (autoritativ) und der daraus erzeugten
`variant_map` (Variante → Patient → Liste von Vorkommens-IDs); die Map
referenziert nur über stabile IDs, keine Record-Kopien, und kann bei Bedarf
neu aufgebaut werden. Direkte selbstreferenzielle Rust-Referenzen werden
vermieden.

### Open
Keine.

## 2026-07-28 — Bestätigung

### Discussed
Ob Implementierung und Harness-Verifikation den Entscheidungen entsprechen.

### Decided
Vom Projektinhaber am 2026-07-28 nach erfolgreicher Implementierung und
vollständiger Harness-Verifikation bestätigt; Item nach `archive.md`
verschoben.

### Open
Keine.
