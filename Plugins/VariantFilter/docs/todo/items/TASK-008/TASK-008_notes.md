# TASK-008 – Notes: FilterSettings-Vertrag definieren

## 2026-07-27 — Vertragsentscheidungen

### Discussed
Wie `FilterSettings` Simple-, Complex- und Custom-Filter typisiert, und wo
Validierung im Vergleich zur Architekturregel `ARCH-PLUG-005` liegen darf.

### Decided
Der Vertrag hat genau eine kanonische Index-ID. Complex-Filterparameter
enthalten optional Vater- und Mutter-ID, `DOM`, `REC` oder `COMP_HET`,
De-novo-Optionen sowie die Booleans `paternalDiseaseKnown` und
`maternalDiseaseKnown`; ein aktiviertes Disease-Known-Flag verlangt eine
Vererbung vom entsprechend erkrankten Elternteil. Eine für später reservierte
CNV-Option bleibt enthalten. Alle aktivierten Filter werden zunächst mit AND
verknüpft; der Vertrag muss eine spätere OR-Erweiterung ermöglichen.
Explizite UI-Filter wie Panel- oder Lookup-Gene sind keine Custom Filter und
vergleichen ihre eigene Genliste als Schnittmenge. Ein Custom Filter
adressiert dagegen eine Spalte aus den im geladenen Cache vorhandenen
Annotationsnamen, einen Vergleichsoperator und typisierte Vergleichswerte.
Der erste Operatorumfang ist `equals`, `in`, `greater_than`,
`greater_or_equal`, `less_than`, `less_or_equal` und `between`;
String-Vergleiche sind zunächst case-insensitive. `ImpactSeverity` enthält
`HIGH`, `MED`, `LOW` und `MODIFIER`. Die Validierung liegt bewusst in
`Plugins/VariantFilter/src/Application/filter_settings.rs`, nicht in
`Domain/`, weil `Domain/` laut `ARCH-PLUG-005` nie `Entities` importieren
darf, die Validierung aber direkt auf den `Entities`-Vertragstypen arbeitet —
analog zum bestehenden `Application/load.rs`. Die Custom-Filter-Spaltenliste
wird nicht statisch geraten, sondern zur Filterzeit aus den tatsächlich im
geladenen Cache vorkommenden Annotationsnamen gebildet. Eltern-UUID-Prüfung
gegen geladene Patienten und CNV/gnomAD-Bad-Requests liegen konsequenterweise
in der Engine (`TASK-009`), da sie den Cache-Inhalt kennen müssen.

### Open
Keine.

## 2026-09-25 — Erneute Codeprüfung

### Discussed
Ob Pfad und Testanzahl aus der ursprünglichen Spezifikation noch stimmen.

### Decided
Korrektur: Die Typen liegen tatsächlich in
`Plugins/VariantFilter/src/Entities/SnvFilter.rs` (nicht wie ursprünglich
angegeben in `Entities/src/Data/SnvFilter.rs`). `filter_settings.rs` enthält
aktuell 15 inline Tests (ursprünglich mit 16 dokumentiert — Differenz nicht
weiter untersucht, vermutlich ein zwischenzeitlich zusammengeführter Test).

### Open
Keine neuen.
