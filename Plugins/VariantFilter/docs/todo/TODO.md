# Project Backlog

Active project work: open, in progress, or awaiting a project-owner decision.
Completed and rejected items are moved to `archive.md`; per-item notes and
specs live in `items/<ID>/`.

Format: Claude_Harness backlog format version 2. The rules are defined in
`docs/techdocs/interfaces.md` of the ToDo Viewer.

## Work items

- `TASK-007` **Explizite Analyseauswahl in UI und API bereitstellen**
  - Uid: 4c338274-154f-49fd-be12-3da239334804.
  - Type: Task.
  - Parent: `STORY-001`.
  - Required for parent: No.
  - Status: Open.
  - Created: 2026-07-29.
  - Area: UserApi / UI / VariantFilter.
  - Priority: Important.
  - Dependencies: `TASK-005`.
  - Goal: Den ausdrücklich temporären `analyses[0]`-Workaround durch eine
    bewusste Auswahl einer zum Patienten gehörenden Analyse ersetzen.
  - Completion criteria: Die UI kann die verfügbaren Analysen eines
    Patienten abrufen und darstellen; sie übermittelt Patient und gewählte
    Analyse gemeinsam; das Backend weist Analysen zurück, die nicht über
    `samples → sequences → seq_ana_maps` zum Patienten gehören; die
    automatische Auswahl und ihre Workaround-Warnung werden entfernt; API-,
    Zuordnungs- und UI-Tests decken erfolgreiche sowie ungültige
    Auswahlfälle ab.
  - Summary: Noch nicht begonnen;
    `Application/load.rs::selection_warnings()` gibt weiterhin die
    `TemporaryAnalysisAutoSelection`-Warnung aus, solange die Analyse nicht
    explizit gewählt wird.

- `TASK-010` **Paginierte Filter-API bereitstellen**
  - Uid: 7e34584f-55bf-4f24-9d3e-5ae7840264d6.
  - Type: Task.
  - Parent: `STORY-002`.
  - Required for parent: Yes.
  - Status: Open.
  - Created: 2026-07-27.
  - Area: UserApi / VariantFilter.
  - Priority: Prospective.
  - Dependencies: `TASK-009`, `TASK-011`.
  - Goal: Die zunächst vollständige SNV-Filterantwort später um eine
    paginierte API erweitern.
  - Completion criteria: Nur der Cache des aktuellen Benutzers wird
    verwendet; fehlende und veraltete Load-IDs werden erkannt; die Antwort
    enthält die ungefilterte Variantenform mit weniger Varianten, Gesamtzahl
    und Pagination; ein akzeptiertes COMP_HET-Paar enthält beide Varianten;
    große Ergebnisse müssen nicht als ein einzelnes JSON-Dokument übertragen
    werden; API-Tests decken Validierung, Pagination, Familienrollen und
    User-Isolation ab.
  - Summary: Noch nicht begonnen — die vollständige Filterantwort soll
    später um Offset- oder Cursor-Pagination über den bestehenden
    Filterergebnis-Cache ergänzt werden.

- `STORY-001` **SNV-Rohdaten benutzerbezogen laden und cachen**
  - Uid: 8d05df13-9f35-4d63-bf5d-199dc979e95f.
  - Type: Story.
  - Parent: `EPIC-001`.
  - Required for parent: Yes.
  - Status: In progress.
  - Created: 2026-07-27.
  - Area: VariantFilter / MolgenDB / Cache.
  - Priority: Important.
  - Dependencies: `TASK-011`.
  - Goal: Ein API-Nutzer kann SNV-Rohdaten für eine Liste von Patienten
    laden, wobei pro Patient zunächst genau eine Analyse in einen
    ausschließlich diesem Benutzer zugeordneten Cache übernommen wird.
  - Completion criteria: Ein Load kann mehrere Patienten enthalten; pro
    Patient wird genau ein genetischer Datensatz geladen; alle benötigten
    SNV- und Annotationsdaten werden übernommen; ein erfolgreicher Load
    ersetzt den bisherigen User-Cache atomar; fehlgeschlagene oder überholte
    Loads überschreiben keinen gültigen Cache; unterschiedliche Benutzer
    können niemals gegenseitig auf Cache-Daten zugreifen; die Cache-Größe
    ist standardmäßig unbegrenzt und optional begrenzbar.
  - Summary: Nutzer können SNV-Rohdaten mehrerer Patienten laden; die Daten
    liegen danach isoliert im eigenen Cache und werden bei einem neuen Load
    atomar ersetzt.

- `TASK-005` **SNV-Load über die REST-API bereitstellen**
  - Uid: 8fd60842-d497-4ef7-bf18-aa04a6793774.
  - Type: Task.
  - Parent: `STORY-001`.
  - Required for parent: Yes.
  - Status: In progress.
  - Created: 2026-07-27.
  - Area: UserApi / VariantFilter.
  - Priority: Important.
  - Dependencies: `TASK-003`, `TASK-004`, `TASK-011`.
  - Goal: Den vollständigen patientenbezogenen SNV-Load über einen
    Backend-Endpunkt auslösen und seinen erfolgreichen Cache-Stand
    beschreiben.
  - Completion criteria: Die Anfrage enthält die spezifizierte
    Patientenauswahl; die bestehende Benutzeridentität wird an das Plugin
    weitergereicht; die Antwort enthält Load-ID, Patientenanzahl,
    Variantenanzahl, vorhandene Annotationsschlüssel, Laufzeit und
    geschätzte Cache-Größe; der Endpunkt ist bei aktiviertem Swagger-Feature
    in der OpenAPI-Beschreibung sichtbar; Request-Schema, Parameter,
    Erfolgsantwort und Fehlerantworten sind in der Swagger-UI verständlich
    dargestellt und über „Try it out“ aufrufbar; API-Integrationstests
    decken erfolgreiche, fehlerhafte und überholte Loads sowie
    Benutzerisolation ab; ein OpenAPI-/Swagger-Test prüft die
    veröffentlichte Endpunktbeschreibung.
  - Summary: Der REST-Endpunkt `POST /loadSnvData`, über den ein API-Nutzer
    den SNV-Load für ausgewählte Patienten auslöst. Wegen `TASK-006` (toter
    Abbruchpfad bei fehlender Analyse) auf „In progress“ zurückgesetzt.

- `EPIC-001` **SNV-Varianten laden, cachen und filtern**
  - Uid: 91cb4df7-f1cf-4147-b085-b47a8648b366.
  - Type: Epic.
  - Status: In progress.
  - Created: 2026-07-27.
  - Area: VariantFilter / SNV.
  - Priority: Important.
  - Dependencies: None.
  - Goal: SNV-Rohdaten ausgewählter Patienten aus MolgenDB laden, pro
    Benutzer isoliert cachen, im Backend filtern und tabellarisch über die
    REST-API bereitstellen.
  - Completion criteria: Alle erforderlichen Stories sind abgeschlossen;
    SNV-Rohdaten einschließlich dynamischer Annotationen können
    benutzerisoliert geladen und gecacht werden; kombinierbare Filter werden
    vollständig im Backend ausgeführt; Ergebnisse sind vollständig und
    paginiert tabellarisch abrufbar; die SNV-Funktionalität wurde
    vollständig verifiziert.
  - Summary: Genetische SNV-Varianten sollen künftig direkt im Backend
    geladen, gecacht und gefiltert werden können, statt die Rohdaten
    unverarbeitet auszuliefern.

- `EPIC-003` **Fusionen laden und filtern**
  - Uid: 91faaa10-4f1c-42e8-93ed-1e598cb48e8a.
  - Type: Epic.
  - Status: Open.
  - Created: 2026-07-27.
  - Area: VariantFilter / Fusionen.
  - Priority: Prospective.
  - Dependencies: `STORY-001`, `STORY-002`.
  - Goal: Den bestehenden Lade-, Cache-, Filter- und Ausgabeablauf um
    genetische Fusionen erweitern.
  - Completion criteria: Fusionsdaten und Annotationen werden vollständig
    geladen; sie werden benutzerisoliert gecacht; fusionsspezifische Felder
    können typgerecht gefiltert werden; Ergebnisse sind über den bestehenden
    paginierten Tabellenvertrag abrufbar; fusionsspezifische Mapping-,
    Cache-, Filter- und API-Tests bestehen.
  - Summary: Noch nicht begonnen; im aktuellen Code gibt es noch keinerlei
    Fusionsbezug, auch keinen reservierten Platz.

- `STORY-002` **Gecachte SNVs filtern und tabellarisch bereitstellen**
  - Uid: 99b30a6b-489f-4ab3-9567-9431b69efa44.
  - Type: Story.
  - Parent: `EPIC-001`.
  - Required for parent: Yes.
  - Status: In progress.
  - Created: 2026-07-27.
  - Area: VariantFilter / UserApi.
  - Priority: Important.
  - Dependencies: `STORY-001`.
  - Goal: Ein API-Nutzer kann seinen aktuellen SNV-Cache mit dem typisierten
    `FilterSettings`-Vertrag im Backend auswerten und die verbleibenden
    Varianten vollständig abrufen.
  - Completion criteria: Der REST-Vertrag verwendet `FilterSettings` statt
    eines allgemeinen AND/OR-Filterbaums; feste Simple Filter, Complex
    Filter und Custom Filter sind typisiert und validiert; ausschließlich
    der Cache des aktuellen Benutzers wird verwendet; Filterergebnisse
    ersetzen nur den aktuellen Filterergebnis-Cache; jede Prüfung
    entscheidet nur über Behalten oder Verwerfen einer Variante; ein
    akzeptiertes COMP_HET-Paar behält beide Varianten; die Antwort behält
    die ungefilterte Variantenform bei und enthält nur die verbleibenden
    Varianten als vollständige Liste; zusätzlich sind die Ergebnisse
    paginiert abrufbar.
  - Summary: Der geladene SNV-Cache eines Nutzers kann über `POST
    /filterSnvData` mit kombinierbaren Filtern (einfache Feldvergleiche,
    MOI-Logik, freie Spaltenfilter) ausgewertet werden; das Ergebnis liegt
    kurzlebig in einem eigenen Filter-Cache.

- `EPIC-002` **CNVs laden und filtern**
  - Uid: caf37fc6-0eda-4014-946a-07fd3793dfce.
  - Type: Epic.
  - Status: Open.
  - Created: 2026-07-27.
  - Area: VariantFilter / CNV.
  - Priority: Prospective.
  - Dependencies: `STORY-001`, `STORY-002`.
  - Goal: Den bestehenden Lade-, Cache-, Filter- und Ausgabeablauf um Copy
    Number Variations erweitern.
  - Completion criteria: CNV-Rohdaten und Annotationen werden vollständig
    geladen; sie werden benutzerisoliert gecacht; CNV-spezifische Felder
    können typgerecht gefiltert werden; Ergebnisse sind über den bestehenden
    paginierten Tabellenvertrag abrufbar; CNV-spezifische Mapping-, Cache-,
    Filter- und API-Tests bestehen.
  - Summary: Noch nicht begonnen; ein aktiver CNV-Filter ohne geladene
    CNV-Daten wird von der Filterengine bereits als verständlicher Bad
    Request abgewiesen (reservierter Platz in `FilterSettings`).

- `TASK-006` **Toten Abbruchpfad in loadSnvData korrigieren**
  - Uid: d060cb1b-318a-433c-8294-373000e66aa0.
  - Type: Task.
  - Parent: `STORY-001`.
  - Required for parent: Yes.
  - Status: Open.
  - Created: 2026-09-23.
  - Area: VariantFilter.
  - Priority: Important.
  - Dependencies: `TASK-005`.
  - Goal: Bei fehlender `analysis_id` in einer Auswahl wird der SNV-Load
    sauber abgebrochen und eine „not loaded“-Antwort zurückgegeben. Aktuell
    baut `call_variant_filter_post_processing` in
    `Plugins/VariantFilter/src/Api/mod.rs` diese Antwort, verwirft sie aber,
    und die Verarbeitung läuft mit dem bereits abgebrochenen Load-Ticket
    weiter.
  - Completion criteria: Der Pfad gibt die „not loaded“-Antwort zurück und
    veröffentlicht den abgebrochenen Load nicht mehr; ein Test in
    `Plugins/VariantFilter/tests/` deckt den Fall ab.
  - Summary: Behebt einen realen Bug: Die in `TASK-001`/`TASK-005`
    spezifizierte atomare `not_loaded`-Antwort bei fehlender Analyse ist im
    aktuellen Code nicht erreichbar, weil die gebaute Antwort verworfen wird
    statt zurückgegeben zu werden.

- `STORY-004` **Mehrere Caller je Analyse auswerten**
  - Uid: d6c2cb85-bd15-47b1-a88f-26d0ffc88525.
  - Type: Story.
  - Parent: `EPIC-001`.
  - Required for parent: No.
  - Status: Open.
  - Created: 2026-07-27.
  - Area: VariantFilter / Caller.
  - Priority: Prospective.
  - Dependencies: `STORY-001`, `STORY-002`.
  - Goal: Varianten anhand ihrer Nachweise durch mehrere Caller auswählen
    können, beispielsweise nur Varianten, die in mindestens X von Y
    ausgewählten Callern gefunden wurden.
  - Completion criteria: Caller und Versionen sind eindeutig adressierbar;
    die Semantik für X-von-Y-Nachweise ist festgelegt; die Platzierung beim
    Laden, Filtern oder in beiden Phasen ist anhand von Speicherbedarf,
    Wiederverwendbarkeit und Laufzeit entschieden; mehrere Caller-Vorkommen
    derselben Variante bleiben unterscheidbar; Load-, Filter- und
    API-Verhalten sowie Randfälle sind automatisiert verifiziert.
  - Summary: Noch nicht begonnen; im aktuellen Code gibt es weder einen
    Caller-Begriff in `FilterSettings` noch in den Rohdatenstrukturen.

- `TASK-012` **Inline-Tests im VariantFilter nach tests/ verschieben**
  - Uid: e4bf0fd7-9a0e-4ad1-b597-a8fa50176680.
  - Type: Task.
  - Parent: None.
  - Status: Open.
  - Created: 2026-09-23.
  - Area: VariantFilter.
  - Priority: Important.
  - Dependencies: None.
  - Goal: Alle Tests des VariantFilter-Plugins liegen unter
    `Plugins/VariantFilter/tests/`, sodass sie an einem Ort auffindbar und
    ausführbar sind.
  - Completion criteria: Die Inline-Testmodule in `src/Domain/moi.rs` (27),
    `src/Application/filter_settings.rs` (15), `src/Domain/derived.rs` (5),
    `src/Application/filtered_cache.rs` (4) und `src/Api/mod.rs` (1) sind
    nach `tests/` verschoben; bei Tests privater Funktionen ist
    dokumentiert, ob sie nun über die öffentliche Schnittstelle getestet
    werden oder bewusst inline bleiben; Testanzahl und -namen stimmen
    vorher/nachher überein; `cargo test -p VariantFilter` besteht.
  - Summary: Aufräumarbeit, damit alle Tests dem bereits etablierten Muster
    in `tests/filter/` folgen, statt teils inline in den Quelldateien zu
    liegen.

- `STORY-003` **Stringente Gen-MOI-Prüfung vervollständigen**
  - Uid: e4f8a1a1-7e20-4ecc-8bcb-1e2fc06b6a2a.
  - Type: Story.
  - Parent: `EPIC-001`.
  - Required for parent: No.
  - Status: Open.
  - Created: 2026-07-27.
  - Area: VariantFilter / Genetik.
  - Priority: Prospective.
  - Dependencies: `STORY-002`.
  - Goal: Die vorbereitete Gen-MOI-Prüfklasse mit einer fachlich validierten
    Gen-MOI-Quelle verbinden und den Stringent-Modus vollständig auswerten.
  - Completion criteria: Quelle, Gen-Schlüssel und Regeln für mehrere oder
    widersprüchliche MOIs sind festgelegt; die Prüfklasse liefert fachlich
    validierte Ergebnisse statt des Platzhalters; Stringent behandelt
    bekannte und unbekannte Gene entsprechend der festgelegten Regeln; Tests
    decken bekannte, unbekannte und mehrdeutige Gen-MOI-Ergebnisse ab.
  - Summary: `Domain/moi.rs::gene_moi_status()` liefert bewusst immer
    `not_known`, bis eine echte Gen-MOI-Quelle angebunden ist; diese Story
    ersetzt nur diesen Platzhalter.
