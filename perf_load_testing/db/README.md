# DB observation

Der Backend-Code verwendet einen eigenen MSSQL-Pool. In der gelieferten Deployment-Konfiguration:

```json
"max_poolsize": 10
```

## Live-Sampling

```bash
export DB_SERVER='sql.example'
export DB_NAME='EZF'
export DB_LOGIN='ezf-app'          # optional
export POOL_SIZE=10
export DURATION_SECONDS=420

./collect-db-metrics.sh
```

Mit SQL-Login:

```bash
export SQLCMD_EXTRA_ARGS="-U ezf-app -P '...'"
./collect-db-metrics.sh
```

Mit integrierter Authentifizierung:

```bash
export SQLCMD_EXTRA_ARGS="-E"
./collect-db-metrics.sh
```

`estimated_pool_util_pct` ist eine **Schätzung** aus sichtbaren DB-Sessions gegenüber der konfigurierten Pool-Größe. Für eine exakte anwendungsinterne Pool-Belegung müsste der aktuelle `welds-connections`-Pool seinen `status()`-Wert als Runtime-Metrik exponieren.

## Query-Hotspots

Während der Last zusätzlich:

```bash
sqlcmd -S "$DB_SERVER" -d "$DB_NAME" -E -i observe.sql
```

Damit lassen sich aktive Requests, CPU/Wait und die langsamsten laufenden Statements korrelieren.
