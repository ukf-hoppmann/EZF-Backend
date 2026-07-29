# Project Backlog

This file is the authoritative record of concrete project work. It uses backlog
format version 2. Every item records its own type, status, and relationships;
document position and order do not determine lifecycle or hierarchy.

## Work items

- `EZF-EFI-001` **EazyFindings Filter Integration**
  - Type: Epic.
  - Status: Open.
  - Created: 2026-07-27.
  - Area: Plugin-System / Genetische Daten.
  - Priority: Wichtig.
  - Dependencies: None.
  - Goal: Das EZF-Backend um eine möglichst pluginbasierte Verarbeitung genetischer Varianten erweitern, sodass SNV-Rohdaten ausgewählter Patienten aus MolgenDB geladen, pro Benutzer isoliert gecacht, im Backend gefiltert und tabellarisch über die REST-API bereitgestellt werden können.
  - Completion criteria: Der gemeinsame API-Integrationsweg sowie alle erforderlichen Stories sind abgeschlossen; SNV-Rohdaten einschließlich dynamischer Annotationen können benutzerisoliert geladen und gecacht werden; kombinierbare Filter werden vollständig im Backend ausgeführt; Ergebnisse sind paginiert und tabellarisch abrufbar; Performance, Speicherbedarf und Nutzen der KI-gestützten Entwicklung sind dokumentiert; die integrierte Backend-Funktionalität wurde vollständig verifiziert.

- `EZF-EFI-T-001` **Minimalen Plugin-zu-REST-Integrationsweg bereitstellen**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: UserApi / Plugin-System.
  - Priority: Wichtig.
  - Dependencies: None.
  - Goal: Einen minimal-invasiven und für Lade- sowie Filterfunktionen wiederverwendbaren Weg zwischen der bestehenden REST-API und dem VariantFilter-Plugin auswählen und bereitstellen.
  - Completion criteria: Feste VariantFilter-Endpunkte, ein generischer Plugin-Dispatcher und eine Startzeit-Registrierung sind verglichen; die kleinste tragfähige Lösung ist begründet ausgewählt; Lade- und Filterfunktionen können an das konfigurierte Plugin delegiert werden; die verifizierte Benutzeridentität wird weitergereicht; interne Plugin-Funktionen werden nicht unbeabsichtigt öffentlich erreichbar; die Orchestrierung vermeidet einen verschachtelten synchronen Aufruf des MolgenDB-Plugins aus einem bereits durch den globalen Plugin-Manager gesperrten VariantFilter-Plugin.

- `EZF-EFI-S-001` **SNV-Rohdaten benutzerbezogen laden und cachen**
  - Type: Story.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: VariantFilter / MolgenDB / Cache.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-001`.
  - Goal: Ein API-Nutzer kann SNV-Rohdaten für eine Liste von Patienten laden, wobei pro Patient zunächst genau eine Analyse in einen ausschließlich diesem Benutzer zugeordneten Cache übernommen wird.
  - Completion criteria: Ein Load kann mehrere Patienten enthalten; pro Patient wird genau ein genetischer Datensatz geladen; alle benötigten SNV- und Annotationsdaten werden übernommen; ein erfolgreicher Load ersetzt den bisherigen User-Cache atomar; fehlgeschlagene oder überholte Loads überschreiben keinen gültigen Cache; unterschiedliche Benutzer können niemals gegenseitig auf Cache-Daten zugreifen; die Cache-Größe ist standardmäßig unbegrenzt und optional begrenzbar.

- `EZF-EFI-T-002` **SNV-Ladeumfang und Analyseauswahl spezifizieren**
  - Type: Task.
  - Status: Completed.
  - Parent: `EZF-EFI-S-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: MolgenDB / VariantFilter.
  - Priority: Wichtig.
  - Dependencies: None.
  - Goal: Die genaue Datenbankauswahl und das Fehlerverhalten für einen patientenbezogenen SNV-Load festlegen.
  - Context: Das relevante genetische Schema der laufenden Entwicklungsdatenbank wurde am 2026-07-27 mit dem SQLAlchemy-Modell aus `molgendb-v2` verglichen. Tabellen, Spalten, Fremdschlüssel, fachliche Unique Constraints und Check Constraints stimmen für den vorgesehenen SNV-Ladepfad überein. Die vorhandenen Indizes bestehen im Wesentlichen aus Primärschlüssel- und Unique-Constraint-Indizes; eigene Leseindizes für mehrere rückwärts durchlaufene Fremdschlüsselpfade fehlen. Die Entwicklungsdatenbank enthält derzeit keine Analysen oder Varianten und liefert deshalb noch keine empirischen Kardinalitäten.
  - Decisions: Der Load erhält eine Liste aus Patienten-ID und optionaler Analyse-ID. Eine angegebene Analyse muss über `samples → sequences → seq_ana_maps` zum Patienten gehören. Ohne angegebene Analyse wird genau eine vorhandene Analyse automatisch verwendet; keine Analyse und mehrere mögliche Analysen führen zu eindeutigen Fehlern. Doppelte Patientenangaben sind ungültig. Der gesamte Mehrpatienten-Load ist atomar: Kann ein Eintrag nicht aufgelöst oder vollständig geladen werden, wird kein neuer Cache veröffentlicht. Version 1 lädt ausschließlich SNVs und geht fachlich von einem Caller aus.
  - Data scope: Der Leser folgt `patients → samples → sequences → seq_ana_maps → analyses → analysis_specific_variants → variants → simple_variants` sowie `analysis_specific_variants → annotation_maps → annotations`. Geladen werden alle festen SNV-Spalten, alle zugeordneten Annotationen und alle im Ladepfad verfügbaren Datenbank-IDs. `analysis_specific_variants.id` bildet die ursprüngliche Vorkommensgrenze. Tool-, Pipeline-, Referenzgenom- und Analysemetadaten liegen nicht im heißen Filterobjekt; ihre relevanten IDs bleiben für Herkunft und Rückabbildung erhalten. Annotationen werden roh und verlustfrei als Datenbank-Strings einschließlich `annotation_id` übernommen; ursprüngliche Typen können aus der Datenbank allein nicht allgemein rekonstruiert werden.
  - Query boundary: Patienten- und Analyseauflösung, SNV-Vorkommen mit intrinsischen Variantendaten sowie Annotationen werden gestuft geladen. Dadurch werden Annotationen nicht durch einen einzigen großen Join in jede Variantenzeile vervielfacht. Die konkrete Parametrisierung, Batchgröße und Indexnutzung gehören zur Implementierung und Performance-Verifikation.
  - Completion criteria: Eingabe, Analyseauswahl, Fehlerverhalten, Atomarität, Tabellenpfad, Caller-Grenze, Datenumfang, Identitäten, Vorkommensgrenze, Annotationsrepräsentation und Abfragegrenzen sind eindeutig spezifiziert; die Regeln widersprechen weder dem Live-Schema noch dem aktuellen Uploadpfad.
  - Resolution: Vom Projektinhaber am 2026-07-27 fachlich bestätigt.

- `EZF-EFI-T-003` **Dynamisches SNV-Rohdatenmodell definieren**
  - Type: Task.
  - Status: Completed.
  - Parent: `EZF-EFI-S-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: VariantFilter.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-002`.
  - Goal: Ein internes Rohdatenmodell definieren, das vollständige SNV-Daten, Patienten- und Analysezuordnung sowie unbekannte Annotationen verlustfrei abbildet.
  - Context: Der aktuelle MolgenDB-Upload wandelt sämtliche Annotationen vor dem Speichern in Strings um und serialisiert Listen kommasepariert. Das Rohdatenmodell muss deshalb den gespeicherten Wert unverändert erhalten. Alle Annotationen werden dynamisch geladen; ein explizites, versionierbares Mapping hinterlegt nur für bekannte Namen die Interpretation, während unbekannte Werte als Strings behandelt werden. Die Rohdaten bleiben die autoritative, möglichst vollständige Repräsentation des Loads. Der Benutzer-Cache enthält zusätzlich eine daraus abgeleitete `variant_map`; beide Bestandteile werden als ein gemeinsamer Cache-Stand atomar veröffentlicht. Die Map ist ein Filterindex und darf die Rohdaten nicht ersetzen.
  - Decisions: Das bestehende MolgenDB-Schema darf für diese Funktionalität nicht angepasst werden; insbesondere sind keine Migrationen, DDL-Änderungen, neuen Tabellen, Spalten, Constraints oder Indizes Bestandteil dieses Vorhabens. Die Rust-Rohdatenstrukturen und ihre Feldtypen lehnen sich eng an die vorhandenen Tabellen, Primärschlüssel, Fremdschlüssel, Nullbarkeit und Datentypen von `molgendb-v2` an. `simple_variants` werden mit `id`, `variant_id`, `reference_allele`, `alt_allele`, `variant_type`, `reference_allele_hash`, `alt_allele_hash`, `chromosome`, `start_position`, `end_position`, `created_at` und `changed_at` übernommen. Konkrete Vorkommen bewahren mindestens `analysis_specific_variant_id`, `variant_id`, `tool_id` und `analysis_id`; jede geladene Tabelle führt ihren Primärschlüssel und alle für Rückführung oder spätere Updates benötigten Fremdschlüssel und Zeitstempel mit. Die fachliche Identifikation darf nicht allein aus impliziten Map-Schlüsseln abgeleitet werden. Autoritative tabellenähnliche Collections werden als `HashMap<Uuid, Record>` gehalten; Tabellen mit zusammengesetztem Primärschlüssel verwenden einen typisierten zusammengesetzten Schlüssel. `Vec` wird nur für geordnete oder mehrfach vorkommende Beziehungen verwendet, nicht als autoritative Identitätstabelle. Annotationen werden als `Map<String, Vec<AnnotationValue>>` abgebildet. Das Typmapping umfasst zunächst `zygosity` als Enum/String, Read Counts als Integer und die bekannten `is_*`-Annotationen als Boolean; alle übrigen und unbekannten Annotationen bleiben als String interpretierbar, wobei der unveränderte Rohwert erhalten bleibt. Die Cache-Struktur besteht aus `raw_data` und der daraus erzeugten `variant_map` (`Variante → Patient → Liste von Vorkommens-IDs`). `raw_data` ist autoritativ; die Map referenziert Records indirekt über stabile IDs, enthält keine vollständigen Record-Kopien und kann bei Bedarf neu aufgebaut werden. Direkte selbstreferenzielle Rust-Referenzen werden vermieden.
  - Implementation: Das Modell liegt vollständig im neuen `VariantFilter`-Plugin. `SnvRawData` enthält die datenbanknahen Records und typisierten Schlüssel; `SnvDataset` validiert diese Records und erzeugt daraus die ID-basierte `VariantMap`. Ein zentraler Transportvertrag, der MolgenDB-Leser, Cache oder REST-API koppelt, wird erst mit `EZF-EFI-T-001`, `EZF-EFI-T-004` oder `EZF-EFI-T-005` eingeführt, sobald sein tatsächlicher kleinster Umfang feststeht. Das bestehende Datenbankschema blieb unverändert.
  - Verification: Aus der Spezifikation abgeleitete Rust-Tests decken vollständige Felder und Beziehungen, Primär- und Fremdschlüssel, Rückführung jedes Map-Eintrags, mehrere Patienten, Analysen und Caller je Variante, mehrere Werte je Annotationname, bekannte und unbekannte Annotationstypen, Erhalt ungültig interpretierbarer Rohwerte, Serialisierungs-Roundtrips, verwaiste Referenzen und deterministischen Map-Neuaufbau ab. Der Harness-Runner verwendet `cargo llvm-cov`, prüft mindestens 85 Prozent Line Coverage und exportiert JUnit- sowie Cobertura-Evidenz. Die Implementierungsverifikation erreichte 99,64 Prozent Line Coverage für `Plugins/VariantFilter/src`.
  - Completion criteria: Feste Identitäts- und SNV-Felder sind definiert; Annotationen werden als dynamische JSON-kompatible Struktur mit unverändertem Datenbankwert, Annotation-ID und Unterstützung mehrerer Werte je Name abgebildet; das bekannte Typmapping ist explizit und versionierbar, während unbekannte Werte Strings bleiben; analyseabhängige Variantenvorkommen gehen nicht durch Deduplizierung verloren; alle im Ladeumfang verfügbaren Datenbank- und Herkunfts-IDs werden für eine spätere Rückabbildung mitgeführt; `raw_data` und die daraus erzeugte `variant_map` bilden denselben Load-Stand und werden nur gemeinsam atomar veröffentlicht; die Map kann `Variante → Patient → Liste von Vorkommens-IDs` abbilden und löst diese stabil gegen die autoritativen Rohdaten auf; das Modell ist serialisierbar, cachebar und filterbar; der Speichermehrbedarf gegenüber einem einzelnen Cache ist messbar; die spezifizierten kritischen Fälle bestehen und der neue Rust-Code erreicht grundsätzlich mindestens 85 Prozent Line Coverage; das angekündigte MOI-Annotationsfeld kann später als bekannte String- oder Enum-Annotation in das Typmapping aufgenommen werden.
  - Resolution: Vom Projektinhaber am 2026-07-28 nach erfolgreicher Implementierung und vollständiger Harness-Verifikation bestätigt.

- `EZF-EFI-T-004` **SNV-Rohdaten aus MolgenDB extrahieren**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-S-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: MolgenDB / VariantFilter.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-002`, `EZF-EFI-T-003`.
  - Goal: Die spezifizierten SNV-Rohdaten einschließlich dynamischer Annotationen für die ausgewählten Patienten aus MolgenDB extrahieren und in das interne Modell überführen.
  - Context: Die Implementierung soll die bestehende Rust-Schichtung des MolgenDB-Plugins fortführen: typisierte Protokoll- und Request-Auswahl, Dispatch des neuen Ladefalls in `LoadResponse`, eigener Data-Access-Reader, interne DB-Modelle und Rückgabe über ein geeignetes Repository beziehungsweise eine geeignete Response. Die genaue Grenze zwischen MolgenDB-Plugin, VariantFilter-Plugin und API-Orchestrierung wird gemeinsam mit `EZF-EFI-T-001` festgelegt.
  - Completion criteria: Datenbankabfragen sind ausschließlich lesend und parametrisiert; das bestehende MolgenDB-Schema bleibt unverändert und die Änderung enthält weder Migrationen noch DDL; Patienten- und Analysegrenzen werden eingehalten; alle spezifizierten Varianten-, Zuordnungs- und Annotationsdaten einschließlich ihrer IDs werden vollständig gemappt; die Implementierung verwendet die bestehenden Rust-Muster für Connector, Lesetransaktion, Fehlerabbildung und Plugin-Dispatch oder dokumentiert eine notwendige begrenzte Abweichung; Fehler behalten ihre technische Ursache und werden an der Plugin-Grenze angemessen übersetzt; repräsentative Integrationstests bestätigen Varianten-, Vorkommens-, Patienten-, ID- und Annotationszahlen.

- `EZF-EFI-T-005` **Atomaren benutzerisolierten Load-Cache implementieren**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-S-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: VariantFilter / Cache.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-003`.
  - Goal: Einen In-Memory-Cache mit genau einem aktuellen, vollständig einem Benutzer zugeordneten Load bereitstellen.
  - Completion criteria: Der Cache speichert Benutzer-ID, Load-ID oder Generation, Patientenliste, `raw_data`, die daraus erzeugte `variant_map` und Metadaten; `raw_data` ist autoritativ und die Map ein abgeleiteter Filterindex; ein neuer gemeinsamer Cache-Stand wird erst nach vollständig erfolgreichem Load und erfolgreicher Map-Erzeugung veröffentlicht; fehlgeschlagene Loads oder Transformationen lassen den bestehenden Cache unverändert; ältere Loads überschreiben keinen neueren Stand; User-Isolation wird an jeder Lese- und Schreibgrenze durchgesetzt; Rohdaten und Map werden nicht unabhängig voneinander aktualisiert; eine optionale Größenbegrenzung kann vor Veröffentlichung geprüft werden.

- `EZF-EFI-T-006` **SNV-Load über die REST-API bereitstellen**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-S-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: UserApi / VariantFilter.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-001`, `EZF-EFI-T-004`, `EZF-EFI-T-005`.
  - Goal: Den vollständigen patientenbezogenen SNV-Load über einen Backend-Endpunkt auslösen und seinen erfolgreichen Cache-Stand beschreiben.
  - Completion criteria: Die Anfrage enthält die spezifizierte Patientenauswahl; die bestehende Benutzeridentität wird an das Plugin weitergereicht; die Antwort enthält Load-ID, Patientenanzahl, Variantenanzahl, vorhandene Annotationsschlüssel, Laufzeit und geschätzte Cache-Größe; der Endpunkt ist bei aktiviertem Swagger-Feature in der OpenAPI-Beschreibung sichtbar; Request-Schema, Parameter, Erfolgsantwort und Fehlerantworten sind in der Swagger-UI verständlich dargestellt und über „Try it out“ aufrufbar; API-Integrationstests decken erfolgreiche, fehlerhafte und überholte Loads sowie Benutzerisolation ab; ein OpenAPI-/Swagger-Test prüft die veröffentlichte Endpunktbeschreibung.

- `EZF-EFI-S-002` **Gecachte SNVs filtern und tabellarisch bereitstellen**
  - Type: Story.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: VariantFilter / UserApi.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-S-001`.
  - Goal: Ein API-Nutzer kann seinen aktuellen SNV-Cache mit kombinierbaren Backend-Filtern auswerten und das Ergebnis paginiert in tabellarisch darstellbarer Form abrufen.
  - Completion criteria: Filterbedingungen können explizit mit AND und OR kombiniert werden; mehrere gewöhnliche Bedingungen verwenden standardmäßig AND; feste SNV-Felder und dynamische Annotationen sind filterbar; MOI wird zunächst provisorisch als dynamische String-Annotation behandelt: Ist die Annotation vorhanden, wird sie mit dem Filterwert verglichen, fehlt sie bei einer Variante, wird der MOI-Filter für diese Variante ignoriert; ausschließlich der Cache des aktuellen Benutzers wird verwendet; Ergebnisse werden nicht gecacht; die Antwort ist paginiert und enthält die für dynamische Tabellenspalten benötigten Informationen.

- `EZF-EFI-T-007` **Kombinierbaren Filtervertrag definieren**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-S-002`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: VariantFilter / API-Vertrag.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-S-001`.
  - Goal: Einen typisierten Filterbaum für Bedingungen sowie verschachtelte AND- und OR-Gruppen definieren.
  - Completion criteria: Operatoren für Zahlen, Texte, Wahrheitswerte und fehlende Werte sind definiert; feste Felder und dynamische Annotationen können adressiert werden; mehrere Bedingungen verwenden standardmäßig AND; verschachtelte Gruppen sind eindeutig serialisierbar; ungültige Felder, Typen und Operatoren erzeugen verständliche Fehler; MOI wird ausdrücklich als provisorische dynamische String-Annotation modelliert, bei Vorhandensein verglichen und bei Fehlen für die jeweilige Variante ignoriert; Vertrag und Antwortmetadaten kennzeichnen dieses Verhalten als vorläufig, bis Quelle und fachliche MOI-Regeln feststehen.

- `EZF-EFI-T-008` **SNV-Filterengine implementieren**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-S-002`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: VariantFilter.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-007`.
  - Goal: Den definierten Filterbaum deterministisch und ohne Mutation des Caches auf die SNV-Rohdaten anwenden.
  - Completion criteria: AND-, OR- und verschachtelte Gruppen liefern korrekte Ergebnisse; dynamische Annotationen werden typgerecht verglichen; fehlende Annotationen besitzen definiertes Verhalten; das provisorische MOI-Verhalten vergleicht vorhandene Werte und ignoriert den MOI-Filter bei fehlender Annotation für die jeweilige Variante; ungültige oder nicht unterstützte Filter werden abgelehnt; der Rohdaten-Cache bleibt unverändert; Filterergebnisse werden nach Verwendung verworfen; Unit-Tests decken Operatoren, Verknüpfungen, Typfälle, MOI vorhanden/passend, MOI vorhanden/nicht passend, MOI fehlend und weitere Randbedingungen ab.

- `EZF-EFI-T-009` **Paginierte tabellarische Filter-API bereitstellen**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-S-002`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: UserApi / VariantFilter.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-001`, `EZF-EFI-T-008`.
  - Goal: Filterbeschreibung, Load-ID und Pagination über einen Backend-Endpunkt verarbeiten und gefilterte SNVs tabellarisch serialisieren.
  - Completion criteria: Nur der Cache des aktuellen Benutzers wird verwendet; fehlende und veraltete Load-IDs werden erkannt; die Antwort enthält stabile Variantenspalten, dynamische Annotationsspalten oder deren Metadaten, Zeilen, Gesamtzahl und Pagination; unterschiedliche Annotationsstrukturen sind abbildbar; große Ergebnisse müssen nicht als ein einzelnes JSON-Dokument übertragen werden; API-Tests decken Validierung, Pagination und User-Isolation ab.

- `EZF-EFI-S-003` **Technische und KI-gestützte Weiterentwicklung bewerten**
  - Type: Story.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: Performance / Entwicklungsprozess.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-S-001`, `EZF-EFI-S-002`.
  - Goal: Mit reproduzierbarer Evidenz bewerten, ob der Cache technisch sinnvoll ist und ob die weitere KI-gestützte Entwicklung gegenüber der gewohnten Entwicklungsmethode ausreichenden Nutzen bietet.
  - Completion criteria: Datenbank-Load, Mapping, Cache-Veröffentlichung, Speicherverbrauch, Filterung und API-Serialisierung sind getrennt gemessen; repräsentative kleine und große Datenmengen wurden untersucht; wiederholte Filterläufe wurden mit erneutem Datenbank-Load verglichen; Entwicklungszeit, Korrekturen, Testqualität und Review-Aufwand sind dokumentiert; eine nachvollziehbare Empfehlung liegt vor.

- `EZF-EFI-T-010` **Cache- und Filterperformance messen**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-S-003`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: Performance.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-S-001`, `EZF-EFI-S-002`.
  - Goal: Den tatsächlichen Nutzen und die technischen Grenzen des User-Load-Caches mit repräsentativen SNV-Datenmengen messen.
  - Completion criteria: Szenarien für ungefähr 10000 und 1000000 Variantenvorkommen sind definiert; Datenbankzeit, Mappingzeit, Cache-Veröffentlichung, Speicherbedarf, Filterzeit und Serialisierung werden getrennt erfasst; Warm- und Kaltläufe sind unterscheidbar; der Geschwindigkeitsgewinn wiederholter Filterungen ist quantifiziert; Grenzen durch Plugin-Mutex, JSON-Größe oder Speicherverbrauch werden ausgewiesen; Ausführungspläne prüfen insbesondere die derzeit nicht separat indizierten Leserichtungen über `samples.patient_id`, `sequences.sample_id`, `seq_ana_maps.sequence_id`, `analysis_specific_variants.analysis_id`, `simple_variants.variant_id` und `annotation_maps.analysis_specific_variant_id`; erforderliche Indexänderungen sind evidenzbasiert begründet; mehrere reproduzierbare Läufe dokumentieren Umgebung und Streuung.

- `EZF-EFI-T-011` **KI-gestützten Entwicklungsversuch auswerten**
  - Type: Task.
  - Status: Open.
  - Parent: `EZF-EFI-S-003`.
  - Required for parent: Yes.
  - Created: 2026-07-27.
  - Area: Entwicklungsprozess.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-010`.
  - Goal: Den KI-gestützten Entwicklungsprozess dieses Epics nachvollziehbar anhand vorher festgelegter Kriterien bewerten.
  - Completion criteria: Planungs-, Implementierungs-, Test- und Review-Aufwand sind dokumentiert; fehlerhafte KI-Annahmen und notwendige manuelle Korrekturen sind erfasst; Qualität, Wartbarkeit und Testabdeckung werden bewertet; eine begründete Empfehlung für oder gegen die weitere KI-gestützte Entwicklung liegt vor.

- `EZF-EFI-S-004` **MOI- und Vererbungsfilter unterstützen**
  - Type: Story.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: No.
  - Created: 2026-07-27.
  - Area: VariantFilter / Genetik.
  - Priority: Perspektivisch.
  - Dependencies: `EZF-EFI-S-002`.
  - Goal: Das angekündigte, künftig nachgereichte MOI-Annotationsfeld laden und Index-, Duo-, Trio- sowie Vererbungsfilter fachlich auswerten.
  - Context: Das MOI-Feld wird nachgereicht. Bis Quelle und fachliche Regeln feststehen, gilt ausdrücklich eine provisorische Implementierung als dynamische String-Annotation: Ein vorhandener Wert wird mit dem MOI-Filter abgeglichen; fehlt die Annotation bei einer Variante, wird dieser Filter für die Variante ignoriert. Dieses vorläufige Verhalten muss in Vertrag und Antwortmetadaten sichtbar bleiben und wird durch die spätere fachlich validierte MOI-Auswertung ersetzt. Zygosität bleibt als davon getrennte Varianteninformation für die spätere Vererbungsbewertung relevant.
  - Completion criteria: Die MOI-Quelle und fachlichen Regeln sind geklärt; unterstützte Vererbungsmodi sind spezifiziert; Index-, Duo- und Trio-Szenarien liefern genetisch validierte Ergebnisse; nicht unterstützte Konstellationen werden eindeutig behandelt.

- `EZF-EFI-S-005` **CNVs laden und filtern**
  - Type: Story.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: No.
  - Created: 2026-07-27.
  - Area: VariantFilter / CNV.
  - Priority: Perspektivisch.
  - Dependencies: `EZF-EFI-S-001`, `EZF-EFI-S-002`.
  - Goal: Den bestehenden Lade-, Cache-, Filter- und Ausgabeablauf um Copy Number Variations erweitern.
  - Completion criteria: CNV-Rohdaten und Annotationen werden vollständig geladen; sie werden benutzerisoliert gecacht; CNV-spezifische Felder können typgerecht gefiltert werden; Ergebnisse sind über den bestehenden paginierten Tabellenvertrag abrufbar; CNV-spezifische Mapping-, Cache-, Filter- und API-Tests bestehen.

- `EZF-EFI-S-006` **Fusionen laden und filtern**
  - Type: Story.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: No.
  - Created: 2026-07-27.
  - Area: VariantFilter / Fusionen.
  - Priority: Perspektivisch.
  - Dependencies: `EZF-EFI-S-001`, `EZF-EFI-S-002`.
  - Goal: Den bestehenden Lade-, Cache-, Filter- und Ausgabeablauf um genetische Fusionen erweitern.
  - Completion criteria: Fusionsdaten und Annotationen werden vollständig geladen; sie werden benutzerisoliert gecacht; fusionsspezifische Felder können typgerecht gefiltert werden; Ergebnisse sind über den bestehenden paginierten Tabellenvertrag abrufbar; fusionsspezifische Mapping-, Cache-, Filter- und API-Tests bestehen.

- `EZF-EFI-S-007` **REST-Funktionen allgemein durch Plugins deklarieren**
  - Type: Story.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: No.
  - Created: 2026-07-27.
  - Area: Plugin-System / UserApi.
  - Priority: Perspektivisch.
  - Dependencies: `EZF-EFI-T-001`.
  - Goal: Plugins sollen freigegebene REST-Funktionen deklarieren können, ohne für jede Funktion eine individuelle Änderung der statischen UserApi-Routen zu benötigen.
  - Completion criteria: Ein geeigneter Deklarations- oder Dispatchvertrag ist definiert; Plugins können Pfad, Methode, interne Funktion und Berechtigungsanforderung beschreiben; nur explizit freigegebene Funktionen werden veröffentlicht; Routen werden rechtzeitig vor Rocket-Ignition bereitgestellt oder über einen sicheren generischen Dispatcher aufgelöst; ein Beispielplugin sowie Routing- und Sicherheitstests verifizieren die Erweiterbarkeit.

- `EZF-EFI-S-008` **Mehrere Caller je Analyse auswerten**
  - Type: Story.
  - Status: Open.
  - Parent: `EZF-EFI-001`.
  - Required for parent: No.
  - Created: 2026-07-27.
  - Area: VariantFilter / Caller.
  - Priority: Perspektivisch.
  - Dependencies: `EZF-EFI-S-001`, `EZF-EFI-S-002`.
  - Goal: Varianten anhand ihrer Nachweise durch mehrere Caller auswählen können, beispielsweise nur Varianten, die in mindestens X von Y ausgewählten Callern gefunden wurden.
  - Context: Die erste Ausbaustufe geht fachlich von einem Caller aus. Das Datenbankmodell erlaubt über den Schlüssel `(variant_id, tool_id, analysis_id)` mehrere Vorkommen derselben Variante in derselben Analyse; die allgemeine Cache-Struktur bewahrt diese deshalb bereits als Liste von Vorkommen. Noch zu entscheiden ist, ob die Caller-Auswahl den Load begrenzt, als Filter auf dem vollständigen Cache arbeitet oder beide Varianten unterstützt werden.
  - Completion criteria: Caller und Versionen sind eindeutig adressierbar; die Semantik für X-von-Y-Nachweise ist festgelegt; die Platzierung beim Laden, Filtern oder in beiden Phasen ist anhand von Speicherbedarf, Wiederverwendbarkeit und Laufzeit entschieden; mehrere Caller-Vorkommen derselben Variante bleiben unterscheidbar; Load-, Filter- und API-Verhalten sowie Randfälle sind automatisiert verifiziert.

- `EZF-EFI-T-012` **Lokale MolgenDB-Testfixtures direkt laden**
  - Type: Task.
  - Status: Completed.
  - Parent: `EZF-EFI-S-001`.
  - Required for parent: Yes.
  - Created: 2026-07-28.
  - Area: MolgenDB / Testdaten.
  - Priority: Wichtig.
  - Dependencies: `EZF-EFI-T-002`.
  - Goal: Die versionierten genetischen Testfixtures ohne MolgenDB-Upload-API oder API-Key reproduzierbar direkt in die lokale Entwicklungsdatenbank laden.
  - Context: Der Loader ist ausschließlich für lokale Testdaten vorgesehen. Er validiert zunächst alle ausgewählten JSON-Dateien, erzeugt anschließend einen atomaren und idempotenten SQL-Import und verwendet einen technischen Fixture-Benutzer für die verpflichtenden `created_by`-Beziehungen. Die vorhandene Upload-Implementierung aus `molgendb-v2` dient nur als Referenz für Tabellenabbildung und Wertkonvertierung. Am 2026-07-28 wurden Erst- und Wiederholungsimport aller vier JSON-Fixtures einschließlich Edge Cases erfolgreich gegen `ezf-dev-db-1` ausgeführt. Beide Läufe ergaben unverändert vier Fixture-Patienten, vier Analysen, zwölf intrinsische SNVs, fünfzehn SNV-Vorkommen, achtzehn Vorkommen insgesamt, 277 Annotationszuordnungen sowie je ein Fusions-, CNV- und Biomarker-Vorkommen; die gemeinsame Variante blieb zwei Patienten und die Multi-Caller-Variante zwei Caller-Vorkommen zugeordnet.
  - Completion criteria: Eine einzelne JSON-Datei oder alle JSON-Dateien eines Ordners können in deterministischer Reihenfolge geladen werden; der Import benötigt weder laufende MolgenDB-API noch API-Key; Patienten, Analysen, Sequenzen, Caller, SNVs, CNVs, Fusionen, Biomarker und dynamische Annotationen werden mit ihren Beziehungen angelegt; vorhandene natürliche Datensätze und Zuordnungen werden ohne Duplikate wiederverwendet; alle normalen Fixtures werden innerhalb einer Transaktion geladen und bei Fehler vollständig zurückgerollt; der optionale Edge-Case-SQL-Datensatz bleibt anwendbar; lokale Validierung kann ohne Datenbankzugriff ausgeführt werden; automatisierte isolierte Tests bestehen; ein Erstimport und ein identischer Wiederholungsimport gegen eine frisch aufgesetzte lokale Testdatenbank bestätigen die erwarteten Tabellen- und Beziehungszahlen.
  - Resolution: Vom Projektinhaber am 2026-07-28 nach erfolgreichem Erst- und Wiederholungsimport sowie vollständiger automatisierter Verifikation bestätigt.
