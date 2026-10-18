# TASK-001 – Spec: SNV-Ladeumfang und Analyseauswahl spezifizieren

## Data scope

Der Leser folgt `patients → samples → sequences → seq_ana_maps → analyses →
analysis_specific_variants → variants → simple_variants` sowie
`analysis_specific_variants → annotation_maps → annotations`. Geladen werden
alle festen SNV-Spalten, alle zugeordneten Annotationen und alle im Ladepfad
verfügbaren Datenbank-IDs. `analysis_specific_variants.id` bildet die
ursprüngliche Vorkommensgrenze. Tool-, Pipeline-, Referenzgenom- und
Analysemetadaten liegen nicht im heißen Filterobjekt; ihre relevanten IDs
bleiben für Herkunft und Rückabbildung erhalten. Annotationen werden roh und
verlustfrei als Datenbank-Strings einschließlich `annotation_id`
übernommen; ursprüngliche Typen können aus der Datenbank allein nicht
allgemein rekonstruiert werden.

## Query boundary

Patienten- und Analyseauflösung, SNV-Vorkommen mit intrinsischen
Variantendaten sowie Annotationen werden gestuft geladen, damit Annotationen
nicht durch einen einzigen großen Join in jede Variantenzeile vervielfacht
werden. Die konkrete Parametrisierung, Batchgröße und Indexnutzung gehören zu
`TASK-003`.

## Implementation

Umgesetzt im gemeinsamen Transportvertrag, dem parameterisierten
MolgenDB-Reader (`TASK-003`) und dem REST-Vertrag (`TASK-005`).
`analyses[0]` wird explizit durch `ORDER BY a.id` bestimmt
(`Plugins/Database/MolgenDB/sqlscripts/read/genetics/snvLoadedResultData.sql`).
Erfolgreiche Antworten melden die gewählte Analyse-ID; bei mindestens einer
fehlenden Analyse soll atomar `not_loaded` zurückgegeben werden
(`Plugins/VariantFilter/src/Application/load.rs`,
`Plugins/VariantFilter/src/Application/snvloader.rs`).

**Bekannte Abweichung (gefunden 2026-09-25):** In
`Plugins/VariantFilter/src/Api/mod.rs::call_variant_filter_post_processing()`
wird die `not_loaded`-Antwort bei fehlender Analyse zwar gebaut
(`build_not_loaded_response`), aber in eine sofort verworfene lokale Variable
geschrieben und nicht zurückgegeben; die Funktion läuft danach in
`publish_loaded(...)` weiter, obwohl das Ticket bereits per `abort_load`
verworfen wurde. Der spezifizierte atomare `not_loaded`-Pfad ist damit aktuell
nicht wie vorgesehen erreichbar. Details in den Notes dieses Items.

## Verifikation

Reader-, Plugin- und API-Tests decken mehrere Patienten, stabile Auswahl,
doppelte Patienten, fehlende Analyse, beschreibende Warnungen und
unveränderten Alt-Cache ab. Der oben genannte Abbruchpfad-Bug wurde beim
Lesen des aktuellen Codes am 2026-09-25 gefunden und ist durch keinen der
bestehenden Tests abgedeckt (sonst wäre er aufgefallen).
