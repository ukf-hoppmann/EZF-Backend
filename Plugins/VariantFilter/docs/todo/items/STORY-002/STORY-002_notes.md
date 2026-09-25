# STORY-002 – Notes: Gecachte SNVs filtern und tabellarisch bereitstellen

## 2026-07-27 — Filtersemantik

### Discussed
Wie `Application::filter_engine::run_filter` den typisierten Filtervertrag
ohne Mutation des sessionbezogenen SNV-Caches anwendet, und wie MOI-Prüfungen
(DOM, REC, COMP_HET) sowie Custom-/Simple-Filter zusammenspielen.

### Decided
Alle aktivierten Filter werden in der ersten Ausbaustufe konjunktiv (AND)
angewandt; eine spätere OR-Verknüpfung darf nicht verbaut werden.
`SnvCache` enthält gemeinsam veröffentlichte Rohdaten und `variant_map`;
`FilteredResultCache` hält genau ein erfolgreiches Filterergebnis und wird
mit dem nächsten erfolgreichen Load bzw. Session-Ende ersetzt/geleert. Simple
Filter prüfen nur Index-Varianten und reduzieren vor komplexen Prüfungen.
SNVs werden über Chromosom, Position, Referenz- und Alternativallel
verglichen; ein fehlender Eltern-Eintrag gilt als Wildtyp. Der erste
Genvergleich verwendet `hugo_symbol`, bleibt aber austauschbar für eine
spätere Umstellung auf `hgnc_id`. DOM, REC und COMP_HET werden aus Zygosität
und Familienkonstellation ausgewertet; LOH gilt als HOM, `unk` wird
ignoriert. COMP_HET hält bei einem akzeptierten Paar beide heterozygoten
Varianten im selben Gen; ohne Phasing gilt ein passendes Paar zunächst als
COMP_HET. Die noch nicht angebundene Gen-MOI-Prüfklasse liefert `not_known`:
ohne Stringent bleibt der Treffer erhalten, mit Stringent wird er verworfen
(siehe `STORY-003`). Ein aktiver gnomAD-Filter ohne geladene Frequenzspalte
und ein CNV-Filter ohne CNV-Daten liefern einen verständlichen Bad Request.

### Open
Genlisten werden als Schnittmenge beider Wertlisten verglichen; vor der
Produktivsetzung muss die tatsächliche Speicherform von Gennamen validiert
werden.

## 2026-09-25 — Erneute Codeprüfung

### Discussed
Ob die Entscheidungen noch mit dem aktuellen Code übereinstimmen, nachdem
`Application/filter_engine.rs` in ein Modulverzeichnis aufgeteilt wurde.

### Decided
Bestätigt: `run_filter()` bleibt der einzige Orchestrierungs-Einstiegspunkt
(`Application/filter_engine/mod.rs`), Aufteilung in `comparators.rs`,
`complex.rs`, `custom.rs`, `simple.rs`, `trim.rs` ist strukturell, der
öffentliche Vertrag ist unverändert. `FilteredResultCache` existiert
weiterhin in `Application/filtered_cache.rs`.

### Open
Keine neuen.
