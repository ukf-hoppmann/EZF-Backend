#!/usr/bin/env bash
set -euo pipefail

PID="${PID:-}"
DURATION_SECONDS="${DURATION_SECONDS:-420}"
INTERVAL_SECONDS="${INTERVAL_SECONDS:-1}"
OUTPUT="${OUTPUT:-process-metrics.csv}"

if [[ -z "$PID" ]]; then
  echo "Usage: PID=<backend-pid> DURATION_SECONDS=420 ./collect-process-metrics.sh" >&2
  exit 2
fi

kill -0 "$PID" 2>/dev/null || {
  echo "PID $PID is not running." >&2
  exit 2
}

printf 'timestamp,pid,cpu_pct,rss_kb,threads\n' > "$OUTPUT"

end=$((SECONDS + DURATION_SECONDS))
while (( SECONDS < end )); do
  now="$(date -Is)"
  read -r cpu rss threads < <(
    ps -p "$PID" -o %cpu=,rss=,nlwp= | awk '{printf "%s %s %s\n",$1,$2,$3}'
  )
  printf '%s,%s,%s,%s,%s\n' "$now" "$PID" "$cpu" "$rss" "$threads" >> "$OUTPUT"
  sleep "$INTERVAL_SECONDS"
done

echo "Wrote $OUTPUT"
