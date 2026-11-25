#!/usr/bin/env bash
set -euo pipefail

: "${DB_SERVER:?Set DB_SERVER}"
: "${DB_NAME:?Set DB_NAME}"

DURATION_SECONDS="${DURATION_SECONDS:-420}"
INTERVAL_SECONDS="${INTERVAL_SECONDS:-1}"
OUTPUT="${OUTPUT:-db-metrics.csv}"
POOL_SIZE="${POOL_SIZE:-10}"
DB_LOGIN="${DB_LOGIN:-}"

command -v sqlcmd >/dev/null || {
  echo "sqlcmd is required." >&2
  exit 2
}

if [[ -n "$DB_LOGIN" ]]; then
  LOGIN_FILTER="AND s.login_name = '$(printf '%s' "$DB_LOGIN" | sed "s/'/''/g")'"
else
  LOGIN_FILTER=""
fi

printf 'timestamp,user_sessions,running_requests,sum_cpu_ms,sum_wait_ms,max_elapsed_ms,pool_size,estimated_pool_util_pct\n' > "$OUTPUT"

end=$((SECONDS + DURATION_SECONDS))
while (( SECONDS < end )); do
  now="$(date '+%Y-%m-%dT%H:%M:%S%z')"

  result="$(
    sqlcmd -S "$DB_SERVER" -d "$DB_NAME" ${SQLCMD_EXTRA_ARGS:-} -W -h -1 -s '|' -Q "
      SET NOCOUNT ON;
      SELECT
        (SELECT COUNT(*)
           FROM sys.dm_exec_sessions s
          WHERE s.is_user_process = 1
            AND s.database_id = DB_ID()
            $LOGIN_FILTER) AS user_sessions,
        (SELECT COUNT(*)
           FROM sys.dm_exec_requests r
           INNER JOIN sys.dm_exec_sessions s ON s.session_id = r.session_id
          WHERE r.database_id = DB_ID()
            AND s.is_user_process = 1
            $LOGIN_FILTER) AS running_requests,
        (SELECT COALESCE(SUM(r.cpu_time), 0)
           FROM sys.dm_exec_requests r
           INNER JOIN sys.dm_exec_sessions s ON s.session_id = r.session_id
          WHERE r.database_id = DB_ID()
            AND s.is_user_process = 1
            $LOGIN_FILTER) AS sum_cpu_ms,
        (SELECT COALESCE(SUM(r.total_elapsed_time - r.cpu_time), 0)
           FROM sys.dm_exec_requests r
           INNER JOIN sys.dm_exec_sessions s ON s.session_id = r.session_id
          WHERE r.database_id = DB_ID()
            AND s.is_user_process = 1
            $LOGIN_FILTER) AS sum_wait_ms,
        (SELECT COALESCE(MAX(r.total_elapsed_time), 0)
           FROM sys.dm_exec_requests r
           INNER JOIN sys.dm_exec_sessions s ON s.session_id = r.session_id
          WHERE r.database_id = DB_ID()
            AND s.is_user_process = 1
            $LOGIN_FILTER) AS max_elapsed_ms;
    " | tr -d '\r' | tail -n 1
  )"

  IFS='|' read -r sessions requests cpu wait max_elapsed <<< "$result"

  if [[ -z "${sessions:-}" ]]; then
    sessions=0
    requests=0
    cpu=0
    wait=0
    max_elapsed=0
  fi

  util="$(awk -v active="$sessions" -v pool="$POOL_SIZE" 'BEGIN { if (pool==0) print 0; else printf "%.2f", 100*active/pool }')"

  printf '%s,%s,%s,%s,%s,%s,%s,%s\n' \
    "$now" "$sessions" "$requests" "$cpu" "$wait" "$max_elapsed" "$POOL_SIZE" "$util" \
    >> "$OUTPUT"

  sleep "$INTERVAL_SECONDS"
done

echo "Wrote $OUTPUT"
