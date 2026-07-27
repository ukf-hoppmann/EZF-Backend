# Refactoring-Roadmap

Stand: 2026-07-02  
Ziel: konkrete Reihenfolge fuer Stabilitaet, Security und bessere Erweiterbarkeit. Diese Roadmap basiert auf statischer Analyse; Builds/Tests wurden nicht ausgefuehrt.

## Phase 0: Sofortige Guardrails

- Secrets rotieren und aus dem Repo entfernen: `Rocket.toml`-Secret, feste `apikey: "1234"`-Werte und Swagger-Key-Ausgabe ersetzen.
- Build-Skripte stoppen, die `Cargo.toml` schreiben. Bis zur Bereinigung nur in sauberem Branch oder isolierter Kopie bauen.
- Docker-Reproduzierbarkeit herstellen: `rust:latest` pinnen und `cargo update` aus Dockerfiles entfernen.
- CI als nicht-mutierendes Quality Gate einfuehren: `cargo check`, `cargo test` fuer nicht-DB-abhaengige Crates, `cargo fmt --check`, `cargo clippy` und Secret-Scan.

Akzeptanzkriterien:

- Ein normaler Build veraendert keine getrackten Dateien.
- Keine produktivnahen Secrets/API-Keys liegen im Repository.
- Pull Requests laufen gegen ein Mindest-Quality-Gate.

## Phase 1: Security-Fixes

- JWT-Validierung korrigieren: `validate_exp` aktivieren, erlaubte Algorithmen serverseitig festlegen, Clock-Skew definieren und `insecure_disable_signature_validation()` entfernen oder begruendet isolieren.
- Session-Modell serverseitig machen: Session-ID, User, Ablaufzeit und Token-Status in einer expliziten Session-Struktur speichern; eingehende Cookie-Attribute nicht als Ablaufquelle nutzen.
- `no_login_required` absichern: Start ausserhalb lokaler Dev-Umgebung verweigern oder Feature nur in separatem Dev-Binary erlauben.
- API-Key-Schutz ersetzen oder sauber konfigurieren: keine Keys in OpenAPI-Beschreibungen, keine Default-Keys, Rotation dokumentieren.
- Security-Logging redaktieren: keine JWT-Signaturen, keine vollstaendigen Token-Daten, keine Session-IDs und keine unnoetigen Personendaten in Logs.

Akzeptanzkriterien:

- Abgelaufene IdP-Tokens werden abgelehnt.
- Ein falsch gebautes no-login Artefakt startet nicht in produktivnaher Umgebung.
- Logs enthalten keine Token- oder Secret-Werte.

## Phase 2: Runtime-Robustheit und Datenintegritaet

- Transaktionsmakros aendern: Commit-/Rollback-Fehler auswerten, Fehler propagieren, Cache erst nach erfolgreichem Commit invalidieren.
- `unwrap`/`expect`/`panic!` in API-, Auth- und Persistenzpfaden durch strukturierte Fehler ersetzen. Startpunkt: JWT-Claims, `/version`, Config-Factories, File-Requests.
- SQL-Identifier validieren: Sortierspalten und Filter-IDs ueber serverseitige Allowlists abbilden; keine Request-Strings direkt in `ORDER BY`.
- `to_static_str` aus Request-Pfaden entfernen und APIs auf `String`, `&str` mit Lifetimes oder `Cow<'a, str>` umstellen.
- Globale Locks entschärfen: Mutex nur fuer Lookup/State-Update halten; DB-/Plugin-Operationen ausserhalb globaler Locks ausfuehren.
- ODBC-Pfad korrigieren oder deaktivieren: echte Parameterbindung statt String-Ersetzung, keine `CString::from_raw`-Ownership ueber fremde Pointer.

Akzeptanzkriterien:

- Commit-Fehler fuehren zu Fehlerantwort und keiner Erfolgsmeldung.
- Manipulierte Sortierfelder werden kontrolliert abgelehnt.
- Langsame DB-Requests blockieren nicht pauschal alle anderen Use-Case-Aufrufe.

## Phase 3: Architektur und Erweiterbarkeit

- String-Protokolle durch typisierte Command-/Request-Objekte ersetzen. Separator-Formate wie `database|params`, `username;query` und `params:scripts` schrittweise kapseln.
- `GeneralFunctionFactory` und API-Routen entkoppeln: neue Use-Cases ueber registrierte Handler statt wachsende Match-Bloecke.
- Response-Typen typisieren: Downcasts auf konkrete Repositories reduzieren und explizite Result-Enums fuer API-/Use-Case-Ergebnisse einfuehren.
- Singleton-Factories durch injizierbare App-State-Strukturen ersetzen. Rocket Managed State und explizite Context-Objekte bevorzugen.
- Plugin-Vertrag haerten: Version/ABI, erlaubte Plugin-Pfade, Vertrauensmodell und Fehlerverhalten dokumentieren; `unimplemented!()` Defaults aus Plugin-Traits entfernen.
- Login/no-login-Routenduplikation abbauen: gemeinsame Handler-Funktionen mit vorgeschalteter Auth-Policy nutzen.

Akzeptanzkriterien:

- Ein neuer Use-Case braucht keine Aenderung an mehreren unzusammenhaengenden Match-Bloecken.
- Tests koennen App-State isoliert initialisieren.
- Runtime-Fehler aus fehlenden Downcasts verschwinden aus Kernpfaden.

## Phase 4: Tests, Observability und Dokumentation

- Unit-Tests fuer Security-Logik: abgelaufene Tokens, fehlende Claims, falsche Audience, Session-Ablauf, Logout.
- Integrationstests fuer API-Fehlerverhalten: technische Fehler duerfen nicht als `Json(None)` erscheinen.
- SQL-Builder-Tests fuer Sortier-/Filter-Allowlists und Injection-Payloads.
- Transaktionstests mit simuliertem Commit-Fehler.
- Architekturartefakte ergaenzen: Root-README, C4-Kontext/Container, Auth-/Session-Modell, ADRs fuer Plugin-System, Build-Feature-Modell und Config-Profile.
- Monitoring-Konzept definieren: strukturierte Fehlercodes, Request-Korrelation, Security-Audit-Events und Datenschutzregeln fuer Logs.

Akzeptanzkriterien:

- CI fuehrt schnelle Unit- und Security-Regressionstests automatisch aus.
- Architekturentscheidungen sind per ADR nachvollziehbar.
- Fehler- und Security-Ereignisse sind messbar, ohne sensible Daten zu loggen.

