# Projekt-Backlog – Archiv

Abgeschlossene und abgelehnte Einträge, nach der Entscheidung des
Projektverantwortlichen unverändert aus `TODO.md` übernommen.

Format: Claude_Harness backlog format version 1. Die Regeln stehen im Skill
`todo` des Plugins claude-harness (`skills/todo/format.md`).

## Work items

- `TASK-002` **Dynamisches SNV-Rohdatenmodell definieren**
  - Type: Task.
  - Parent: `STORY-001`.
  - Required for parent: Yes.
  - Status: Completed.
  - Created: 2026-07-27.
  - Area: VariantFilter.
  - Priority: Important.
  - Dependencies: `TASK-001`.
  - Goal: Ein internes Rohdatenmodell definieren, das vollständige SNV-Daten, Patienten- und Analysezuordnung sowie unbekannte Annotationen verlustfrei abbildet.
  - Completion criteria: Feste Identitäts- und SNV-Felder sind definiert; Annotationen werden als dynamische JSON-kompatible Struktur mit unverändertem Datenbankwert, Annotation-ID und Unterstützung mehrerer Werte je Name abgebildet; das bekannte Typmapping ist explizit und versionierbar, während unbekannte Werte Strings bleiben; analyseabhängige Variantenvorkommen gehen nicht durch Deduplizierung verloren; alle im Ladeumfang verfügbaren Datenbank- und Herkunfts-IDs werden für eine spätere Rückabbildung mitgeführt; `raw_data` und die daraus erzeugte `variant_map` bilden denselben Load-Stand und werden nur gemeinsam atomar veröffentlicht; die Map kann `Variante → Patient → Liste von Vorkommens-IDs` abbilden und löst diese stabil gegen die autoritativen Rohdaten auf; das Modell ist serialisierbar, cachebar und filterbar; der Speichermehrbedarf gegenüber einem einzelnen Cache ist messbar; die spezifizierten kritischen Fälle bestehen und der neue Rust-Code erreicht grundsätzlich mindestens 85 Prozent Line Coverage; das angekündigte MOI-Annotationsfeld kann später als bekannte String- oder Enum-Annotation in das Typmapping aufgenommen werden.
  - Resolution: Vom Projektinhaber am 2026-07-28 nach erfolgreicher Implementierung und vollständiger Harness-Verifikation bestätigt.
  - Summary: `SnvRawData` und die daraus erzeugte `VariantMap` bilden das interne, verlustfreie Rohdatenmodell für SNVs inklusive dynamischer Annotationen.
  - Notes: `items/TASK-002/TASK-002_notes.md`
  - Spec: `items/TASK-002/TASK-002_spec.md`

- `STORY-005` **REST-Funktionen allgemein durch Plugins deklarieren**
  - Type: Story.
  - Parent: None.
  - Status: Completed.
  - Created: 2026-07-27.
  - Area: Plugin-System / UserApi.
  - Priority: Prospective.
  - Dependencies: `TASK-011`.
  - Goal: Plugins sollen freigegebene REST-Funktionen deklarieren können, ohne für jede Funktion eine individuelle Änderung der statischen UserApi-Routen zu benötigen.
  - Completion criteria: Ein geeigneter Deklarations- oder Dispatchvertrag ist definiert; Plugins können Pfad, Methode, interne Funktion und Berechtigungsanforderung beschreiben; nur explizit freigegebene Funktionen werden veröffentlicht; Routen werden rechtzeitig vor Rocket-Ignition bereitgestellt; ein Beispielplugin sowie Routing- und Sicherheitstests verifizieren die Erweiterbarkeit.
  - Resolution: Implementierung im Code umgesetzt und konfiguriert; Architektur-Regeln in `.harness/project-rules.md` (Abschnitt `ARCH-API-*`) definiert.
  - Summary: `PluginManifest`/`PluginEndpointDescriptor` und `IPlugin::handle_endpoint()` (im `UseCases`-Crate) erlauben Plugins, ihre REST-Endpunkte selbst zu deklarieren; `UserApi` bleibt für Rocket, HTTP, CORS, Auth und OpenAPI zuständig.
  - Spec: `items/STORY-005/STORY-005_spec.md`

- `TASK-013` **Lokale MolgenDB-Testfixtures direkt laden**
  - Type: Task.
  - Parent: None.
  - Status: Completed.
  - Created: 2026-07-28.
  - Area: MolgenDB / Testdaten.
  - Priority: Important.
  - Dependencies: `TASK-001`.
  - Goal: Die versionierten genetischen Testfixtures ohne MolgenDB-Upload-API oder API-Key reproduzierbar direkt in die lokale Entwicklungsdatenbank laden.
  - Completion criteria: Eine einzelne JSON-Datei oder alle JSON-Dateien eines Ordners können in deterministischer Reihenfolge geladen werden; der Import benötigt weder laufende MolgenDB-API noch API-Key; Patienten, Analysen, Sequenzen, Caller, SNVs, CNVs, Fusionen, Biomarker und dynamische Annotationen werden mit ihren Beziehungen angelegt; vorhandene natürliche Datensätze und Zuordnungen werden ohne Duplikate wiederverwendet; alle normalen Fixtures werden innerhalb einer Transaktion geladen und bei Fehler vollständig zurückgerollt; der optionale Edge-Case-SQL-Datensatz bleibt anwendbar; lokale Validierung kann ohne Datenbankzugriff ausgeführt werden; automatisierte isolierte Tests bestehen; ein Erstimport und ein identischer Wiederholungsimport gegen eine frisch aufgesetzte lokale Testdatenbank bestätigen die erwarteten Tabellen- und Beziehungszahlen.
  - Resolution: Vom Projektinhaber am 2026-07-28 nach erfolgreichem Erst- und Wiederholungsimport sowie vollständiger automatisierter Verifikation bestätigt.
  - Summary: `docs/TestCases/molgen/upload_test_fixtures.py` lädt die versionierten JSON-Testfixtures reproduzierbar direkt in die lokale Entwicklungsdatenbank, ohne MolgenDB-API oder API-Key.
  - Notes: `items/TASK-013/TASK-013_notes.md`

- `TASK-001` **SNV-Ladeumfang und Analyseauswahl spezifizieren**
  - Type: Task.
  - Parent: `STORY-001`.
  - Required for parent: Yes.
  - Status: Completed.
  - Created: 2026-07-27.
  - Area: MolgenDB / VariantFilter.
  - Priority: Important.
  - Dependencies: None.
  - Goal: Die genaue Datenbankauswahl und das Fehlerverhalten für einen patientenbezogenen SNV-Load festlegen.
  - Completion criteria: Eingabe, Analyseauswahl, Fehlerverhalten, Atomarität, Tabellenpfad, Caller-Grenze, Datenumfang, Identitäten, Vorkommensgrenze, Annotationsrepräsentation und Abfragegrenzen sind eindeutig spezifiziert; die Regeln widersprechen weder dem Live-Schema noch dem aktuellen Uploadpfad.
  - Resolution: Vom Projektinhaber am 2026-09-25 bestätigt.
  - Summary: Die Spezifikation legt fest, welche Analyse pro Patient geladen wird und wie mit fehlenden Analysen umgegangen wird — inklusive des bewusst temporären `analyses[0]`-Workarounds, solange die UI keine Analyseauswahl kennt (siehe `TASK-007`).
  - Notes: `items/TASK-001/TASK-001_notes.md`
  - Spec: `items/TASK-001/TASK-001_spec.md`

- `TASK-003` **SNV-Rohdaten aus MolgenDB extrahieren**
  - Type: Task.
  - Parent: `STORY-001`.
  - Required for parent: Yes.
  - Status: Completed.
  - Created: 2026-07-27.
  - Area: MolgenDB / VariantFilter.
  - Priority: Important.
  - Dependencies: `TASK-001`, `TASK-002`.
  - Goal: Die spezifizierten SNV-Rohdaten einschließlich dynamischer Annotationen für die ausgewählten Patienten aus MolgenDB extrahieren und in das interne Modell überführen.
  - Completion criteria: Datenbankabfragen sind ausschließlich lesend und parametrisiert; das bestehende MolgenDB-Schema bleibt unverändert und die Änderung enthält weder Migrationen noch DDL; Patienten- und Analysegrenzen werden eingehalten; alle spezifizierten Varianten-, Zuordnungs- und Annotationsdaten einschließlich ihrer IDs werden vollständig gemappt; die Implementierung verwendet die bestehenden Rust-Muster für Connector, Lesetransaktion, Fehlerabbildung und Plugin-Dispatch oder dokumentiert eine notwendige begrenzte Abweichung; Fehler behalten ihre technische Ursache und werden an der Plugin-Grenze angemessen übersetzt; repräsentative Integrationstests bestätigen Varianten-, Vorkommens-, Patienten-, ID- und Annotationszahlen.
  - Resolution: Vom Projektinhaber am 2026-09-25 bestätigt.
  - Summary: Die eigentliche Datenbankabfrage gegen MolgenDB, die SNVs und Annotationen für die ausgewählten Patienten lädt.
  - Spec: `items/TASK-003/TASK-003_spec.md`

- `TASK-004` **Atomaren benutzerisolierten Load-Cache implementieren**
  - Type: Task.
  - Parent: `STORY-001`.
  - Required for parent: Yes.
  - Status: Completed.
  - Created: 2026-07-27.
  - Area: VariantFilter / Cache.
  - Priority: Important.
  - Dependencies: `TASK-002`.
  - Goal: Einen In-Memory-Cache mit genau einem aktuellen, vollständig einem Benutzer zugeordneten Load bereitstellen.
  - Completion criteria: Der Cache speichert Benutzer-ID, Load-ID oder Generation, Patientenliste, `raw_data`, die daraus erzeugte `variant_map` und Metadaten; `raw_data` ist autoritativ und die Map ein abgeleiteter Filterindex; ein neuer gemeinsamer Cache-Stand wird erst nach vollständig erfolgreichem Load und erfolgreicher Map-Erzeugung veröffentlicht; fehlgeschlagene Loads oder Transformationen lassen den bestehenden Cache unverändert; ältere Loads überschreiben keinen neueren Stand; User-Isolation wird an jeder Lese- und Schreibgrenze durchgesetzt; Rohdaten und Map werden nicht unabhängig voneinander aktualisiert; eine optionale Größenbegrenzung kann vor Veröffentlichung geprüft werden.
  - Resolution: Vom Projektinhaber am 2026-09-25 bestätigt.
  - Summary: Der Cache hält pro Benutzer genau einen aktuellen, vollständigen Load-Stand und schützt ihn vor gleichzeitigen oder überholten Schreibvorgängen.
  - Spec: `items/TASK-004/TASK-004_spec.md`

- `TASK-008` **FilterSettings-Vertrag definieren**
  - Type: Task.
  - Parent: `STORY-002`.
  - Required for parent: Yes.
  - Status: Completed.
  - Created: 2026-07-27.
  - Area: VariantFilter / API-Vertrag.
  - Priority: Important.
  - Dependencies: `STORY-001`.
  - Goal: Den typisierten POST-Vertrag `FilterSettings` für registrierte Simple-, Complex- und Custom-Filter definieren.
  - Completion criteria: `FilterSettings`, Simple- und Complex-Parameter sowie `CustomFilter` sind eindeutig serialisierbar; Elternrollen sind für Index-only, Duo und Trio validiert; komplexe Modi und die Wirkung aller aktivierten Optionen sind beschrieben; Custom Filter definieren Spalte, Datentyp, Operator und dessen Werte; ungültige Felder, Typen, Operatoren und Familienkonstellationen erzeugen verständliche Fehler; der Vertrag begrenzt die erste Ausbaustufe auf SNVs und dokumentiert die vorbereitete Gen-MOI-Prüfung sowie Stringent korrekt.
  - Resolution: Vom Projektinhaber am 2026-09-25 bestätigt.
  - Summary: Definiert das JSON-Schema, mit dem ein API-Nutzer Filter (Feldvergleiche, Vererbungsmodus, freie Spaltenfilter) beschreibt.
  - Notes: `items/TASK-008/TASK-008_notes.md`
  - Spec: `items/TASK-008/TASK-008_spec.md`

- `TASK-009` **SNV-Filterengine implementieren**
  - Type: Task.
  - Parent: `STORY-002`.
  - Required for parent: Yes.
  - Status: Completed.
  - Created: 2026-07-27.
  - Area: VariantFilter.
  - Priority: Important.
  - Dependencies: `TASK-008`.
  - Goal: Die typisierten `FilterSettings`-Filter deterministisch und ohne Mutation des Caches auf SNV-Rohdaten anwenden.
  - Completion criteria: Simple Filter reduzieren nur Index-Varianten und vermeidbare Wiederholungsscans; VariantMatcher vergleicht SNVs über Chromosom, Position, Referenz- und Alternativallel; fehlende Elternvarianten werden als Wildtyp behandelt; LOH wird als HOM behandelt und `unk` ignoriert; Index-only-, Duo- und Trio-Prüfungen liefern die spezifizierten DOM-, REC- und COMP_HET-Ergebnisse; COMP_HET findet zwei verschiedene heterozygote Varianten im selben Gen und behält beide bei; die Gen-MOI-Prüfklasse liefert zunächst `not_known`, wobei Stringent diesen Status verwirft und der nicht-stringente Modus ihn durchlässt; `SnvCache` bleibt unverändert, während eine erfolgreiche Filterung den vorherigen Filterergebnis-Cache ersetzt; Unit-Tests decken Variantenvergleich, Zygositätsfälle, Familienfälle, COMP_HET-Paare, Stringent und nicht-stringentes `not_known`, Operatoren sowie Randfälle ab.
  - Resolution: Vom Projektinhaber am 2026-09-25 bestätigt.
  - Summary: Die eigentliche Filter- und MOI-Auswertungslogik, die aus den Rohdaten und den `FilterSettings` das Filterergebnis berechnet.
  - Spec: `items/TASK-009/TASK-009_spec.md`

- `TASK-011` **Minimalen Plugin-zu-REST-Integrationsweg bereitstellen**
  - Type: Task.
  - Parent: None.
  - Status: Completed.
  - Created: 2026-07-27.
  - Area: UserApi / Plugin-System.
  - Priority: Important.
  - Dependencies: None.
  - Goal: Einen minimal-invasiven und für Lade- sowie Filterfunktionen wiederverwendbaren Weg zwischen der bestehenden REST-API und dem VariantFilter-Plugin auswählen und bereitstellen.
  - Completion criteria: Feste VariantFilter-Endpunkte, ein generischer Plugin-Dispatcher und eine Startzeit-Registrierung sind verglichen; die kleinste tragfähige Lösung ist begründet ausgewählt; Lade- und Filterfunktionen können an das konfigurierte Plugin delegiert werden; die verifizierte Benutzeridentität wird weitergereicht; interne Plugin-Funktionen werden nicht unbeabsichtigt öffentlich erreichbar; die Orchestrierung vermeidet einen verschachtelten synchronen Aufruf des MolgenDB-Plugins aus einem bereits durch den globalen Plugin-Manager gesperrten VariantFilter-Plugin.
  - Resolution: Vom Projektinhaber am 2026-09-25 bestätigt.
  - Summary: Das Plugin meldet seine REST-Endpunkte über ein Manifest an und die UserApi delegiert Anfragen typisiert daran, statt eigene Routen pro Funktion zu pflegen.
  - Spec: `items/TASK-011/TASK-011_spec.md`
