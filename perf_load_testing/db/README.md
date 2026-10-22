# Paralleler DB-Latenztest

Dieser fokussierte Test misst die Antwortlatenz des echten Backend-Pfads `GET /getPatientList?query=table=patients` bei steigender Parallelität. Er braucht nur einen gültigen `SID_TOKEN`; SQL-Server-Zugangsdaten, `sqlcmd`, Backend-PID und Log-Capture sind keine Voraussetzungen.

## Schnellstart

Im Projektverzeichnis:

```bash
export BASE_URL='http://127.0.0.1:8081'
export SID_TOKEN='...'
./perf_load_testing/db/run-parallel-latency.sh
```

Voraussetzungen: Backend läuft, `k6` ist installiert und die Session bleibt für den gesamten Test gültig. Derselbe Cookie wird bewusst von allen VUs geteilt. Der Test ist read-only und fragt die Patientenliste ab.

## Laststufen und Dauer

Standard: `1 2 4 8 10 16 24 32` gleichzeitige VUs, 20 Sekunden pro Stufe und 5 Sekunden Warm-up. Beispiel für einen kürzeren Test:

```bash
LOADS='1 4 8 16 32' DURATION_SECONDS=10 WARMUP_SECONDS=3 \
  ./perf_load_testing/db/run-parallel-latency.sh
```

Ergebnisse werden nach `perf_load_testing/results/parallel-db-latency/<Zeitstempel>/` geschrieben. `matrix.csv` enthält eine Zeile pro Laststufe mit Request-Rate, p50/p95/p99, maximaler Latenz und Fehlerquote. `vus-<N>.json` und `vus-<N>.csv` enthalten die jeweilige Einzelmessung.

## Interpretation

Vergleiche insbesondere p95/p99 und Requests/s zwischen den Laststufen. Steigt die Latenz stark, während der Durchsatz kaum zunimmt, deutet dies auf einen Engpass im getesteten Request-Pfad hin. HTTP 429/503 und 5xx zeigen Kapazitäts- oder Backendfehler; HTTP 401 stoppt den Lauf, damit kein Authentifizierungsfehler als Lastmessung missverstanden wird.

Gemessen wird die HTTP-Antwortzeit des realen `getPatientList`-Pfads, nicht ausschließlich die reine SQL-Ausführungszeit. Sie umfasst auch Authentifizierung, Plugin-Dispatch und Verarbeitung im Backend. Wenn der HTTP-Test einen Engpass zeigt und die genaue Phase lokalisiert werden soll, können die vorhandenen Backend-Timing-Logs oder SQL-Server-Metriken separat aktiviert werden; sie sind absichtlich nicht Teil dieses schlanken Tests.

Der Test führt die Laststufen im selben Backend-Prozess nacheinander aus. Dadurch kann der Connection Pool zwischen Stufen bereits aufgebaute Verbindungen wiederverwenden. Für belastbare Vergleiche sollten Backend, Datenbestand, Session-Gültigkeit und Konfiguration zwischen Baseline und Vergleichslauf unverändert bleiben.
