# EZF-Backend Performance / Load Test

Dieses Paket enthält einen Lasttest für den hochgeladenen Backend-Stand.

## Getestete Laststufen

- 100
- 250
- 500
- 1000 parallele VUs

## Messwerte

Je Endpoint:

- p50
- p95
- p99
- Requests
- Durchsatz (Requests/s)
- Fehlerquote
- client-sichtbare Kapazitätsablehnungen (HTTP 429/503)
- HTTP 503 / Plugin-Overload
- HTTP 5xx

Begleitend:

- Backend CPU
- Backend RSS Memory
- Backend Thread Count
- SQL Server active sessions
- SQL running requests
- SQL CPU/Wait
- angenäherte DB-Pool-Auslastung

## Voraussetzungen

- laufendes EZF-Backend
- `k6`
- `jq`
- `sqlcmd` nur für den DB-Sampler
- gültige `sid_token`-Session
- Keycloak/UMA erreichbar
- Testdaten/IDs für ProcessTracker und VariantFilter

## k6 installieren

Die Installationsbefehle werden im Verzeichnis `perf_load_testing/` ausgeführt. Der Runner meldet jetzt explizit, wenn `k6` fehlt. Unter Debian/Ubuntu reicht:

```bash
./install-k6.sh
./install-k6.sh --check
```

Alternativ kannst du einen vorhandenen k6-Binary explizit setzen:

```bash
export K6_BIN=/opt/k6/k6
```

Offizielle Installationswege gibt es auch über APT, DNF/YUM, Homebrew, Windows oder Docker.

## Schnellstart

```bash
cd perf_load_testing

export BASE_URL='http://127.0.0.1:8081'
export SID_TOKENS_FILE='/absolute/path/to/sid-tokens.txt'  # different valid sid_token per VU
export REFRESH_SID_TOKEN='...'  # separate session close to expiry for auth-refresh

# persistPatient benötigt einen bekannten, isolierten Testpatienten.
export PERSIST_PATIENT_BODY_FILE="$PWD/fixtures/persist-patient.json"
export PATIENT_ID='...'

./k6/run-matrix.sh
```

Das Standardprofil verwendet die Session-Authentifizierung und benötigt für reguläre Endpunkte einen eigenen gültigen Session-Cookie je VU (mindestens so viele Einträge wie die höchste Laststufe). `auth-refresh` verwendet separat `REFRESH_SID_TOKEN` bzw. `REFRESH_SID_TOKENS[_FILE]`; dort ist das gezielte Teilen einer Session Teil des Tests. Das Standardprofil enthält `persistPatient`; deshalb muss `PERSIST_PATIENT_BODY_FILE` auf einen isolierten Testpatienten und einen für den Test geeigneten idempotenten Payload zeigen.

## API-seitige Backpressure vor `spawn_blocking`

Die API begrenzt dynamische Plugin-Aufrufe zusätzlich mit einem gemeinsamen, nicht wartenden
Admission-Gate. Das Gate wird vor `spawn_blocking` geprüft. Bei voller Kapazität erhält der Client
sofort HTTP 503 mit `code=plugin_overloaded`; es wird kein zusätzlicher Blocking-Task für diesen
Request gestartet. Derselbe Gate-Check gilt für interne `getProcessById`-Aufrufe während der
Autorisierung.

| Variable | Default | Bedeutung |
|---|---:|---|
| `EZF_API_PLUGIN_DISPATCH_CAPACITY` | `32` | Maximale Anzahl gleichzeitig zugelassener API-zu-Plugin-Dispatches, einschließlich bereits gestarteter Blocking-Tasks |

Das Gate hält einen Permit bis zum tatsächlichen Ende der synchronen Plugin-Ausführung. Die Zahl
ist global für die API, nicht pro Plugin. Sie kann unabhängig von den PluginHost-Limits eingestellt
werden. Ändern erfordert einen Neustart des Backends.

Die Load-Test-Ausgabe ergänzt die 503-Zählung um API-Gate-Ablehnungen, PluginHost-Overloads, eine
clientseitige Anzahl zugelassener Plugin-Requests sowie kumulative serverseitige Snapshots der
eingeplanten und gestarteten Tasks und der gleichzeitigen Auslastung. Task-Snapshots entstehen bei API-Gate-Ablehnungen;
bei kleinen Laststufen ohne Ablehnungen bleibt dieser Snapshot leer bzw. `0`. Für diese Stufen ist
`dispatch_tasks_inferred` der clientseitige Cross-Check.

Gezielter Lauf nur für den Haupt-Hotspot mit allen vier Laststufen:

```bash
export BACKEND_PID=12345  # durch die PID des laufenden Backend-Prozesses ersetzen
ENDPOINTS=getPatientList \
RESULT_ROOT="$PWD/results/dispatch-backpressure" \
./k6/run-matrix.sh
```

## Plugin-Worker-Kapazität

Der PluginHost trennt drei unabhängige Grenzen pro Plugin. Sie werden beim Laden der Plugins
aus der Umgebung gelesen; Änderungen erfordern daher einen Neustart des Backends.

| Variable | Default | Bedeutung |
|---|---:|---|
| `EZF_PLUGIN_WORKER_THREADS` | `16` | Anzahl persistenter Host-Threads, die Plugin-Aufrufe dispatchen können |
| `EZF_PLUGIN_PROCESS_WORKERS` | `1` | Mindestanzahl unabhängiger PluginWorker-Prozesse je Plugin (1–16) |
| `EZF_PLUGIN_PROCESS_MAX_WORKERS` | wie Minimum | Optionale Obergrenze für Auto-Scale-up (Minimum–16); ohne explizite Angabe bleibt die Poolgröße statisch |
| `EZF_PLUGIN_PROCESS_SCALE_UP_IN_FLIGHT_PER_WORKER` | `2` | In-flight-Schwelle je Worker; alle Worker des vollständigen Zielpools müssen diese Schwelle erreichen |
| `EZF_PLUGIN_PROCESS_SCALE_UP_COOLDOWN_MS` | `5000` | Mindestabstand zwischen Scale-up-Entscheidungen |
| `EZF_PLUGIN_PROCESS_SCALE_DOWN_IDLE_MS` | `300000` | Mindest-Leerlaufzeit eines Workers vor Scale-down; Worker mit Session-Affinität bleiben erhalten |
| `EZF_PLUGIN_PROCESS_SCALE_DOWN_COOLDOWN_MS` | `30000` | Mindestabstand zwischen Scale-down-Entscheidungen |
| `EZF_PLUGIN_PROCESS_SUPERVISOR_INTERVAL_MS` | `250` | Intervall für Exit-Erkennung, Restart und Skalierungsentscheidungen |
| `EZF_PLUGIN_PROCESS_RESTART_BACKOFF_INITIAL_MS` | `1000` | Erste Wartezeit vor einem Worker-Replacement |
| `EZF_PLUGIN_PROCESS_RESTART_BACKOFF_MAX_MS` | `30000` | Maximale exponentielle Restart-Verzögerung |
| `EZF_PLUGIN_PROCESS_MAX_CAPABILITY_REQUESTS_PER_CALL` | `4096` | Soft-Limit für Host-/Datenbank-Capability-Aufrufe je Top-Level-Plugin-Aufruf (1–16384); Überschreitung wird als `ResourceLimitExceeded` zurückgegeben, ohne den Worker sofort zu beenden; absolutes Abbruchlimit: `32768` |
| `EZF_PLUGIN_MAX_CONCURRENT_CALLS` | `32` | Maximale Zahl zugelassener Aufrufe insgesamt, einschließlich laufender und wartender Aufrufe |
| `EZF_PLUGIN_QUEUE_CAPACITY` | `24` | Maximale Zahl zusätzlicher Jobs, die auf Worker warten dürfen; volle Queue führt zu kontrollierter Ablehnung |

Die Runtime-Werte (Threads, Prozess-Minimum/Maximum, Admission und Queue) gelten pro Plugin. Das Capability-Soft-Limit gilt je Top-Level-Aufruf im `process`-Modus. Im `in_process`-Modus begrenzt `min(worker_threads, max_concurrent_calls)` die effektive Parallelität. Im `process`-Modus führt jeder Prozess weiterhin genau einen Top-Level-IPC-Aufruf gleichzeitig aus. Die effektive Parallelität ist daher `min(worker_threads, max_concurrent_calls, live_worker_process_count)`. `process_worker_count` bleibt das konfigurierte Minimum; das optionale `EZF_PLUGIN_PROCESS_MAX_WORKERS` aktiviert dynamisches Wachstum bis zu dieser Obergrenze. 16 Host-Threads ist der aktuelle Arbeitsdefault aus dem gemessenen Lasttest, aber keine universell optimale Dimensionierung; auf dem Zielsystem erneut validieren. Ein sinnvoller erster Test ist beispielsweise:

```bash
export EZF_PLUGIN_EXECUTOR=process
export EZF_PLUGIN_WORKER_THREADS=16
export EZF_PLUGIN_PROCESS_WORKERS=2
export EZF_PLUGIN_PROCESS_MAX_WORKERS=4
export EZF_PLUGIN_PROCESS_SCALE_UP_IN_FLIGHT_PER_WORKER=2
export EZF_PLUGIN_PROCESS_SCALE_UP_COOLDOWN_MS=5000
export EZF_PLUGIN_PROCESS_SCALE_DOWN_IDLE_MS=300000
export EZF_PLUGIN_PROCESS_SCALE_DOWN_COOLDOWN_MS=30000
export EZF_PLUGIN_PROCESS_RESTART_BACKOFF_INITIAL_MS=1000
export EZF_PLUGIN_PROCESS_RESTART_BACKOFF_MAX_MS=30000
export EZF_PLUGIN_PROCESS_MAX_CAPABILITY_REQUESTS_PER_CALL=4096
export EZF_PLUGIN_MAX_CONCURRENT_CALLS=32
export EZF_PLUGIN_QUEUE_CAPACITY=24
# Backend mit dieser Umgebung starten bzw. neu starten.
```

`MAX_CONCURRENT_CALLS` kann bewusst kleiner als `WORKER_THREADS + QUEUE_CAPACITY` gewählt werden,
um die Gesamtzahl laufender plus wartender Aufrufe enger zu begrenzen. Prozess-Pooling startet
mehrere unabhängige Plugin-Instanzen. Deshalb werden Session-gebundene Requests innerhalb eines
Prozesses gehalten; Prozess-lokale globale Zustände werden dagegen nicht zwischen Instanzen
synchronisiert. Plugins mit globalem mutablem Zustand oder nicht-idempotenten Startup-/Unload-
Nebenwirkungen müssen vor einer Erhöhung auf Pooling geprüft werden. Der Standard bleibt deshalb
bei einem Prozess. Eine zu kleine Queue kann bei Bursts früh zu HTTP 503 führen; eine sehr große
Queue erhöht Wartezeit und belegten Speicher, ohne den Durchsatz der Worker zu erhöhen.

## PersistPatient

Vorab die Template-Datei mit einem **bestehenden Testpatienten** versehen:

```bash
cp fixtures/persist-patient.template.json fixtures/persist-patient.json
```

Dann `PATIENT_ID` und Werte so anpassen, dass der Write idempotent bleibt.

## ProcessTracker IDs

Setzen:

```bash
export PT_PROCESS_ID='...'
export PT_PROCESS_VALUE_ID='...'
export PT_FORM_ID='...'
export PT_PARENT_FORM_VALUE_ID='...'
export PT_CHILD_FORM_VALUE_ID='...'
export PT_FIELD_ID='...'
export PT_VIEW_TABLE='patients'
```

## VariantFilter

Für Load/Filter mindestens:

```bash
export SNV_PATIENT_IDS='uuid1,uuid2'
```

`POST /loadSnvData` lädt die SNV-Daten pro VU in die jeweilige Session. Bei Filtermessungen folgt optional `POST /filterSnvData`; `GET /getSnvState` prüft den Sitzungsstatus und `GET /getSnvTable` liest die paginierte Tabellenansicht.

## Token refresh

Für einen gezielten Refresh-Stresstest:

```bash
export REFRESH_SID_TOKEN='session-cookie-near-expiry'
```

Der Session-Cookie sollte kurz vor dem Access-Token-Ablauf stehen. Mit demselben Cookie testen mehrere VUs bewusst den per-session Refresh-Lock.

Für mehrere Sessions:

```bash
export REFRESH_SID_TOKENS='cookie1,cookie2,cookie3,...'
```

## Mutierende ProcessTracker-Endpunkte

Standardmäßig **nicht** aktiviert.

```bash
export ENABLE_MUTATING_ENDPOINTS=1
export PT_TEMPLATE_BODY_FILE='...'
export PT_FORM_BODY_FILE='...'
export PT_RECURSIVE_FORM_BODY_FILE='...'
export PT_EXPORT_QUERY='...'
export PT_IMPORT_QUERY='...'
./k6/run-matrix.sh
```

Nur mit isolierter Testdatenbank verwenden.

## Einzelnen Endpoint testen

Für reguläre Session-Authentifizierung braucht auch dieser Test einen eigenen gültigen Cookie je VU:

```bash
export SID_TOKENS_FILE='/absolute/path/to/sid-tokens.txt'

TARGET_ENDPOINT=getPatientList \
VUS=500 \
HOLD_SECONDS=60 \
RAMP_SECONDS=15 \
BASE_URL="$BASE_URL" \
SID_TOKENS_FILE="$SID_TOKENS_FILE" \
k6 run k6/endpoint.js
```

## Backend-Metriken

Backend PID bestimmen und parallel:

```bash
PID=<backend-pid> \
DURATION_SECONDS=420 \
OUTPUT=process-metrics.csv \
./ops/collect-process-metrics.sh
```

Alternativ sammelt `run-matrix.sh` CPU, RSS-Speicher und Thread-Anzahl automatisch mit, wenn
`BACKEND_PID` auf den PID des Backend-Prozesses gesetzt wird:

```bash
BACKEND_PID=<backend-pid> \
PROCESS_METRICS_INTERVAL_SECONDS=1 \
./k6/run-matrix.sh
```

In `results/<endpoint>/matrix.csv` stehen dann neben p50/p95/p99 und Ziel-Endpoint-Requests/s auch die
Fehlerquote, Anzahl der HTTP-429/503-Kapazitätsantworten, durchschnittliche CPU-Last,
durchschnittlicher und maximaler RSS-Speicher (MiB) sowie durchschnittliche und maximale
Thread-Anzahl. Die HTTP-429/503-Zahl ist ein client-sichtbarer Indikator und nicht identisch mit
dem internen `PluginHealthSnapshot.rejected_calls`-Zähler. Ohne `BACKEND_PID` bleiben die
Prozessmetriken auf `NA`.

## SQL-Server- und DB-Pool-Metriken

Der integrierte DB-Sampler läuft standardmäßig im Sekundentakt und erfasst SQL-Server-Prozess-CPU aus dem neuesten Scheduler-Monitor-Sample (nicht zwingend jede Sekunde aktualisiert), System-Idle-Zeit, runnable tasks, aktive Worker und geschätzte verbleibende Worker-Kapazität, Worker-Queue, Blocking, Pending Memory Grants, Page Life Expectancy sowie SQL-Batch-Requests/s und Datenbank-I/O (IOPS, Intervall-Latenz und MB/s). Die Rohzeitreihe landet je Laststufe in `db-<vus>.csv`; die wesentlichen Mittel-/Maximal-/Minimalwerte werden in `matrix.csv` ergänzt.

```bash
export DB_SERVER='sql.example'
export DB_NAME='EZF'
export DB_LOGIN='ezf-app'   # SQL-Login des Backends empfohlen
export POOL_SIZE=10
export DURATION_SECONDS=420
export INTERVAL_SECONDS=1

./db/collect-db-metrics.sh
```

Dazu braucht die Monitoring-Verbindung je nach SQL-Server-Version `VIEW SERVER STATE` oder `VIEW SERVER PERFORMANCE STATE` (SQL Server 2022+). Fehlende Berechtigungen erzeugen einen klaren Fehler; sie werden nicht mehr als Messwerte von null maskiert. Eine detaillierte Live-Momentaufnahme liefert `db/observe.sql` (aktive Wait-Typen, Blocking, Top Statements, Datei-I/O und kumulative Server-Waits). Kumulative `sys.dm_os_wait_stats` sind serverweit und nicht automatisch auf den laufenden Test beschränkt.

Die SQL-Server-Sessions sind nur ein Näherungswert für die Auslastung des Rust-Pools. Verwende die `DB_POOL_SNAPSHOT`-Ereignisse aus dem Backend für die exakte Pool-Belegung; `elapsed_minus_cpu_ms` ist die Differenz aktiver Request-Zeit und CPU-Zeit, keine exakte Wartezeitmessung.

## Auswertung

Pro Endpoint entsteht:

```text
results/<endpoint>/
  100.json
  250.json
  500.json
  1000.json
  100.log
  250.log
  500.log
  1000.log
  matrix.csv
```

Zusammenführen von p50/p95/p99:

```bash
cat results/getPatientList/matrix.csv
```

## Erwartete Architektur-Bottlenecks

Der Test ist bewusst so strukturiert, dass folgende Limits getrennt sichtbar werden:

```text
Rocket:
  16 async workers
  max_blocking = 512

PluginHost:
  max_concurrent_calls = 32 / Plugin
  bei voller Admission -> HTTP 503

MolgenDB:
  max_poolsize = 10
  Transaktion pro DB-Operation
```

Die Analyse dazu steht in:

`ARCHITECTURE_PERF_ANALYSIS.md`

## Beobachtungsgrenze Plugin Queue

Der aktuelle Code exponiert keine echte Queue-Tiefe. Die Worker-Queue und das Admission-Gate sind gleich groß; Überlast wird am Gate abgewiesen.

Für die aktuelle Version sind daher:

- `active_calls`
- Delta von `rejected_calls`
- HTTP 503

die relevanten Überlastindikatoren.

## Sicherheits-Hinweis

Das mitgelieferte Projektarchiv enthält laut Projekt-README umgebungsbezogene Credential-/Secret-Materialien. Für Lasttests ausschließlich frische, isolierte Test-Credentials verwenden.

## Fokussierter getPatientList-DB-Konkurrenztest und Phasen-Timing

Der Test misst `getPatientList` über eine reproduzierbare VU-Matrix. Die Ergebnisse jeder Ausführung landen in einem eigenen Verzeichnis; `RUN_LABEL` benennt die Baseline bzw. den Vergleichslauf. Standardmäßig gibt es einen Warm-up und eine Abkühlpause zwischen den Laststufen.

Vor dem Start des Backends für einen Messlauf `EZF_DB_TIMING=1` setzen und dessen append-only Log in eine Datei schreiben. Die Messung ergänzt Timing-Zeilen für:

- Pool-Checkout: Semaphore-Wartezeit, Slot-Reservierung, `SELECT 1`-Ping, Neuverbindung und Belegung am Checkout.
- Zeitbasierte Pool-Snapshots im Sekundentakt, damit die mittlere/maximale Belegung nicht nur von Checkout-Ankunftszeitpunkten abhängt.
- Datenbankaufruf: Parameterbindung, Transaktionsbeginn, SQL-Ausführung/Zeilenabruf, Decode/Mapping der DB-Spalten, Commit und Gesamtdauer.
- `getPatientList`: Query-Aufbau, Patientenabfrage, Identifier-Abfrage und -Mapping sowie das finale Patient-Mapping.

Beispiel für eine gestartete Backend-Instanz, bei der die eigentliche Startkommandozeile durch die im Projekt vorhandene ersetzt wird. `BACKEND_LOG_FILE` muss auf die vom Backend-Logger verwendete Datei zeigen, standardmäßig `$EZFBACKEND_HOME/log/backend.log`; eine reine stdout/stderr-Umleitung ist nicht die maßgebliche Timing-Quelle.

```bash
export EZFBACKEND_HOME="/pfad/zum/EZF-Backend"
export EZF_DB_TIMING=1
export EZF_MSSQL_POOL_VALIDATION_INTERVAL_SECS=0
export BACKEND_LOG_FILE="$EZFBACKEND_HOME/log/backend.log"
# Danach den üblichen Backend-Startbefehl mit diesem Environment ausführen.
```

`EZF_MSSQL_POOL_VALIDATION_INTERVAL_SECS=0` erhält das bisherige Verhalten: bei jeder Ausleihe wird `SELECT 1` ausgeführt. Ein positiver Wert, z. B. `30`, prüft eine Pool-Verbindung bei normaler Wiederverwendung erst erneut, wenn sie mindestens 30 Sekunden im Pool unbenutzt lag. Nach einem fehlgeschlagenen DB-Aufruf wird die nächste Ausleihe unabhängig von der Frist validiert; schlägt die Transaktionsbereinigung fehl, wird die Verbindung verworfen. Dieser Schalter ist zunächst für einen kontrollierten A/B-Test gedacht; bevor ein positiver Wert produktiv verwendet wird, müssen Fehler-/Reconnect-Verhalten und Resultate unter realer Last validiert werden.

Fokussierter DB-Latenz-Baseline-Lauf (der Runner verwendet standardmäßig 1/2/4/8/10/16/24/32 VUs):

```bash
cd perf_load_testing
RUN_LABEL=ping-every-checkout \
BASE_URL='http://127.0.0.1:8081' \
SID_TOKEN='...' \
BACKEND_PID='<backend-pid>' \
BACKEND_LOG_FILE="$EZFBACKEND_HOME/log/backend.log" \
PROCESS_METRICS_INTERVAL_SECONDS=1 DB_METRICS_INTERVAL_SECONDS=1 \
DB_SERVER='<sql-server>' DB_NAME='<database>' DB_LOGIN='<app-login>' POOL_SIZE=10 \
./k6/run-getpatient-matrix.sh
```

Für den Vergleich das Backend mit identischer Konfiguration und Datenbasis neu starten, nur die Idle-Validierungsfrist ändern und einen neuen `RUN_LABEL` setzen:

```bash
export EZF_DB_TIMING=1
export EZF_MSSQL_POOL_VALIDATION_INTERVAL_SECS=30
# Backend neu starten; die Anwendungslogdatei bleibt $EZFBACKEND_HOME/log/backend.log.

RUN_LABEL=ping-after-30s \
BASE_URL='http://127.0.0.1:8081' SID_TOKEN='...' \
BACKEND_PID='<backend-pid>' BACKEND_LOG_FILE="$EZFBACKEND_HOME/log/backend.log" \
PROCESS_METRICS_INTERVAL_SECONDS=1 DB_METRICS_INTERVAL_SECONDS=1 \
DB_SERVER='<sql-server>' DB_NAME='<database>' DB_LOGIN='<app-login>' POOL_SIZE=10 \
./k6/run-getpatient-matrix.sh
```

Die Skripte erfassen für jede VU-Stufe HTTP-p50/p95/p99, Durchsatz, Fehlerquote und Statuscodes. Mit `BACKEND_PID` kommen CPU/RSS/Thread-Zahlen hinzu; CPU wird als Prozess-CPU-Zeitdelta pro Sample gemessen (kann bei Nutzung mehrerer Kerne über 100 % liegen). Mit `DB_SERVER` und `DB_NAME` werden SQL-Server-DMV-Samples gesammelt. Die zeitbasierte aktive Pool-Belegung wird aus `DB_POOL_SNAPSHOT` berechnet und steht zusätzlich als `pool_active_avg`, `pool_active_max`, `pool_util_avg_pct`, `pool_util_p95_pct` und `pool_util_max_pct` in `matrix.csv`; `timing-summary.csv` enthält die Verteilungen der API-/Plugin-/DB-/Patient-Phasen. `API_PLUGIN_TIMING`, `API_DISPATCH_SNAPSHOT` und `PLUGIN_HOST_SNAPSHOT` werden bei der Extraktion ausdrücklich mitgespeichert. `DB_POOL_TIMING` ergänzt Checkout-Zeitpunkte. Der zusätzliche Wert `sql_sessions_pool_ratio_avg_pct` ist nur das Verhältnis von SQL-Sessions zur konfigurierten Poolgröße und ausdrücklich **keine** Messung der aktiven Pool-Belegung.

`EZF_DB_TIMING=1` erzeugt absichtlich zusätzliche Log-Zeilen. Für einen fairen A/B-Vergleich muss die Option in beiden Läufen aktiv sein. Nach Identifikation der relevanten Phasen den Durchsatz einmal zusätzlich ohne detailliertes Timing-Logging verifizieren, um den Logging-Einfluss abzuschätzen.

Pro Lauf entstehen u. a.:

```text
results/getPatientList-db/<RUN_LABEL>/
  matrix.csv              # HTTP, Prozess- und SQL-Kennzahlen pro VU-Stufe
  timing-summary.csv      # Mittelwert, p50, p95, p99 und Maximum je Backend-Timing-Phase
  <VUs>.json / <VUs>.log  # k6-Rohsummary und Lauf-Log je Stufe
  timing-<VUs>.log        # gefilterte Backend-Timing-Zeilen dieser Stufe
  timing-<VUs>.raw.log    # live erfasster Rohabschnitt während der Laststufe
  timing-<VUs>.tail.log   # Diagnosemeldungen des Log-Followers
  process-<VUs>.csv       # CPU/RSS/Threads, falls BACKEND_PID gesetzt
  db-<VUs>.csv            # SQL-Server-DMV-Samples, falls DB_SERVER/DB_NAME gesetzt
```

Die Standardmatrix dieses fokussierten DB-Latenztests ist `1 2 4 8 10 16 24 32`; Standarddauer sind 20 Sekunden je Stufe mit 5 Sekunden Warm-up. Ein einzelner `SID_TOKEN` wird absichtlich von allen VUs geteilt. Dies gilt nur für `run-parallel-latency.sh` bzw. den kompatiblen Einstiegspunkt `run-getpatient-matrix.sh`, nicht für die reguläre k6-Lastmatrix. Für das reguläre Session-Profil sind unabhängige Cookies über `SID_TOKENS_FILE` oder `SID_TOKENS` erforderlich.

## Verifizierter Timing-Lauf für `getPatientList`

`run-getpatient-matrix.sh` liest die k6-Metriken sowohl aus älteren Summary-Dateien mit
`.metrics.<name>.values.*` als auch aus neueren Dateien mit direkt unter
`.metrics.<name>.*` gespeicherten Werten. Die Matrix wird mit einem CSV-Writer erzeugt;
`LC_NUMERIC=C` hält zusätzlich die von `awk` formatierten Dezimalzahlen unabhängig von der
Host-Locale bei einem Punkt als Dezimaltrenner.

Die Standardausgabe liegt unabhängig vom aktuellen Arbeitsverzeichnis immer unter
`perf_load_testing/results/getPatientList-db/<RUN_LABEL>/`. Der Runner gibt den tatsächlich
verwendeten Pfad zu Beginn aus. Damit ist es unerheblich, ob du ihn aus der Projektwurzel oder
aus `perf_load_testing/` startest. `RESULT_BASE` und `RESULT_ROOT` können weiterhin explizit
gesetzt werden.

Für die interne Zeitmessung muss `EZF_DB_TIMING=1` **vor dem Backend-Start** gesetzt werden.
Das nachträgliche Setzen in der k6-Shell aktiviert die in `OnceLock` zwischengespeicherten
Messschalter nicht. Entscheidend ist, dass der Runner die von `log4rs` konfigurierte Anwendungslogdatei
überwacht (`$EZFBACKEND_HOME/log/backend.log`) und nicht nur die umgeleitete Konsolenausgabe. Plugin-Logs
werden über den ABI-Logger an den Host weitergereicht; die Diagnosemeldungen für `PatientMaster` und
`MolgenDB` werden deshalb beim Plugin-Start geschrieben. Die Konsolenausgabe wird separat erfasst.

**Terminal 1 – Backend mit aktivierter Messung starten:**

```bash
cd /pfad/zum/EZF-Backend
export EZFBACKEND_HOME="$PWD"
export BACKEND_LOG_FILE="$EZFBACKEND_HOME/log/backend.log"
export BACKEND_CONSOLE_LOG_FILE="$PWD/perf_load_testing/results/backend-console.log"
BACKEND_LOG_FILE="$BACKEND_LOG_FILE" BACKEND_CONSOLE_LOG_FILE="$BACKEND_CONSOLE_LOG_FILE" \
  ./perf_load_testing/ops/start-backend-with-db-timing.sh -- ./02-ezf-backend.sh server &
echo "Backend-PID: $!"
```

Warte, bis das Backend vollständig gestartet ist. Führe anschließend im selben oder in einem zweiten
Terminal den Lastlauf aus. Bei einem zweiten Terminal den ausgegebenen PID-Wert übernehmen:

```bash
cd /pfad/zum/EZF-Backend
export EZFBACKEND_HOME="$PWD"
export BACKEND_LOG_FILE="$EZFBACKEND_HOME/log/backend.log"
export BACKEND_CONSOLE_LOG_FILE="$PWD/perf_load_testing/results/backend-console.log"
export BACKEND_PID=12345  # durch den zuvor ausgegebenen Backend-PID ersetzen
export SID_TOKEN='...'    # gültiger Test-Session-Token; dieser fokussierte DB-Test teilt ihn bewusst

LOADS="1 2 4 8 10 16 24 32" ./perf_load_testing/k6/run-getpatient-matrix.sh
```

Der Wrapper verwendet `exec`, damit `BACKEND_PID` auf den eigentlichen Backend-Prozess zeigt.
Der Runner kontrolliert – sofern das Betriebssystem dies erlaubt – den Prozess-Environment-Eintrag
`EZF_DB_TIMING`. Die Diagnose für `PatientMaster` und `MolgenDB` wird beim jeweiligen Plugin-Start
über den ABI-Logger ausgegeben; `MSSQL_POOL` meldet seine Konfiguration beim ersten Checkout. Damit
lassen sich Logger-Transport, Plugin-Laden und Ausführung des Pool-Pfads getrennt beurteilen. Nach jeder
Laststufe müssen außerdem mindestens je ein Eintrag mit den Markern
`PATIENT_TIMING`, `DB_QUERY_TIMING` und `DB_POOL_TIMING` im neu hinzugekommenen Logabschnitt
vorhanden sein. Der Runner verfolgt die Anwendungslogdatei während jeder Laststufe live (statt sich
auf einen Byte-Offset vor/nach dem Lauf zu verlassen); damit werden auch Rotation bzw. erneutes Öffnen
der Logdatei besser behandelt. `timing-<VUs>.raw.log` und `timing-<VUs>.tail.log` bleiben zur Diagnose
erhalten. Auch wenn Timing-Datensätze fehlen oder der Summarizer keine Werte extrahiert, wird die
HTTP-Messzeile zuerst in `matrix.csv` gesichert. Die Spalte `timing_status` markiert den Status (`ok`,
`missing_markers`, `unparsed`, `capture_failed` oder `summary_failed`); der Runner beendet den Lauf
anschließend mit Fehlercode 3, damit die Timing-Auswertung nicht versehentlich als vollständig gilt.

Die Standardkonfiguration verlangt die Timing-Prüfung. Für einen rein HTTP-seitigen Lauf ohne
Timing-Instrumentierung kann sie bewusst mit `REQUIRE_TIMING_LOGS=0` deaktiviert werden. Auf einem
System, auf dem der Prozess-Environment nicht ausgelesen werden kann, akzeptiert der Runner nur nach
expliziter Prüfung `BACKEND_TIMING_ENV_CONFIRMED=1`; vorzuziehen ist der oben gezeigte Start-Wrapper.

## SQL-Server-Instrumentierung für `getPatientList` (erforderlich)

`run-getpatient-matrix.sh` verlangt standardmäßig echte SQL-Server-DMV-Samples. Ohne `DB_SERVER` und `DB_NAME` bricht es vor dem Lasttest ab, statt eine scheinbar erfolgreiche Matrix mit `NA`-SQL-Metriken zu schreiben. Die Messungen vom 20.10.2026 enthielten keine `db-100.csv`/`db-100.collector.log`; nur die Prozessmessung lief, weil `DB_SERVER` beim Runner nicht gesetzt war.

Vor dem Start die Zielverbindung und Authentifizierung setzen. Beispiel mit integrierter Authentifizierung:

```bash
export DB_SERVER='sql-hostname-or-instance'
export DB_NAME='EZF'
export SQLCMD_EXTRA_ARGS='-E'
export DB_LOGIN='ezf-app'       # optional: Filter für App-Session-/Request-Zähler
export POOL_SIZE=10             # aktueller Pool bleibt unverändert
export DB_METRICS_INTERVAL_SECONDS=1

# Nur starten, wenn DB_SERVER / DB_NAME und sqlcmd-Zugriff korrekt sind.
AUTH_MODE=backend-capacity \
BASE_URL='http://127.0.0.1:8081' \
LOADS='100' \
./perf_load_testing/k6/run-getpatient-matrix.sh
```

`SQLCMD_EXTRA_ARGS` ist eine whitespace-separierte Liste von `sqlcmd`-Optionen, beispielsweise `-E` oder `-U ezf-app`. Zugangsdaten nicht in Skripte, Ergebnisdateien oder Versionskontrolle schreiben. Der Login benötigt je nach SQL-Server-Version `VIEW SERVER STATE` bzw. `VIEW SERVER PERFORMANCE STATE`.

Der Runner wartet vor k6 auf die erste erfolgreich gelesene DMV-Zeile. Bei Login-, Berechtigungs-, SQL- oder Timeout-Fehlern wird der Lasttest abgebrochen und der Fehler aus `db-<vus>.collector.log` bzw. `db-<vus>.errors.log` ausgegeben. `matrix.csv` ergänzt `sql_metrics_status`, sodass `timing_status=ok` nicht mehr mit erfolgreicher SQL-Server-Messung verwechselt werden kann. Der Collector verwendet begrenzte Login- und Query-Timeouts und prüft die erwartete Anzahl von Feldern, damit `sqlcmd`-Fehlermeldungen nicht unbemerkt als Messwerte eingelesen werden.

Nur für einen bewusst rein backend-seitigen Lauf ohne SQL-Server-Telemetrie kann `REQUIRE_SQL_METRICS=0` gesetzt werden; dieser Lauf ist dann nicht zur Entscheidung über eine Vergrößerung des DB-Pools geeignet.

## UserInfo phase timing and HTTP-client reuse A/B test

The protected-session (`AUTH_MODE=session`) path emits `API_USERINFO_TIMING` records when the
backend starts with `EZF_API_TIMING=1`. The record contains only durations, HTTP status, and a
categorical result; it never includes an access token, response body, or UserInfo claims. The
summarizer reports distributions for `client_build_us`, `client_acquire_us`, `send_us`,
`body_read_us`, `deserialize_us`, and `total_us`, plus counts by result/status.

`AuthService` owns the reusable HTTP client pool through `AppState`. Reuse is enabled by default.
For a controlled A/B comparison, set the variable **before starting the backend**:

- `EZF_USERINFO_CLIENT_REUSE=0`: build a fresh HTTP client for each UserInfo request (baseline).
- `EZF_USERINFO_CLIENT_REUSE=1`: reuse a long-lived client with the same effective TLS/certificate/
timeout profile (test; default if the variable is unset or invalid).

Use `AUTH_MODE=session` for this experiment. `AUTH_MODE=backend-capacity` deliberately bypasses
session authentication and the UserInfo request, so it cannot measure the UserInfo client change.
Restart the backend between A and B, confirm `API_USERINFO_CLIENT_CONFIG reuse_enabled=...` in the
backend log, and keep the session pool, VUs, ramp, duration, and database settings identical. Use
separate `RUN_LABEL`/result directories for A and B. Compare the UserInfo phase percentiles alongside
successful HTTP-200 throughput and latency; client-build time should be present on each request in
baseline mode and normally zero on cache-hit requests in reuse mode.
