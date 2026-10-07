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
- Fehlerquote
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

Der Runner meldet jetzt explizit, wenn `k6` fehlt. Unter Debian/Ubuntu reicht:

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
cd loadtest

export BASE_URL='http://127.0.0.1:8081'
export SID_TOKEN='...'

# persistPatient benötigt einen bekannten, isolierten Testpatienten.
export PERSIST_PATIENT_BODY_FILE="$PWD/fixtures/persist-patient.json"
export PATIENT_ID='...'

./k6/run-matrix.sh
```

Das führt standardmäßig die nicht-destruktiven bzw. read-orientierten Endpunkte aus.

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

`getSnvCache` und `filterSnvData` laden pro VU einmalig den Session-Cache vor dem eigentlichen Mess-Request.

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

```bash
TARGET_ENDPOINT=getPatientList \
VUS=500 \
HOLD_SECONDS=60 \
RAMP_SECONDS=15 \
BASE_URL="$BASE_URL" \
SID_TOKEN="$SID_TOKEN" \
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

## DB-Metriken

```bash
export DB_SERVER='sql.example'
export DB_NAME='EZF'
export DB_LOGIN='ezf-app'
export POOL_SIZE=10
export DURATION_SECONDS=420

./db/collect-db-metrics.sh
```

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
  max_concurrent_calls = 64 / Plugin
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

## Fokussierter getPatientList-DB-Konkurrenztest

Für die DB-Analyse wird ein separater Closed-Loop-Test mit genau einem Request pro VU verwendet:

```bash
BASE_URL='http://127.0.0.1:8081' \
SID_TOKEN='...' \
./k6/run-getpatient-matrix.sh
```

Laststufen: `10 / 25 / 50 / 100 / 250 / 500 / 1000 VUs`.

Zusätzlich werden HTTP-Statuscodes getrennt gezählt (`200/401/403/429/500/503/other`), damit Auth-/Routing-Fehler nicht die DB-Auswertung verfälschen.

Parallel dazu auf dem Backend hostseitig CPU/RSS/Threads sammeln und auf SQL Server die DMV-Auslastung beobachten.
