#!/usr/bin/env bash
set -euo pipefail

# Keep awk/printf decimal separators stable so decimal commas never corrupt CSV columns.
export LC_NUMERIC=C

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PERF_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

BASE_URL="${BASE_URL:-http://127.0.0.1:8081}"
AUTH_MODE="${AUTH_MODE:-session}"
case "$AUTH_MODE" in
  session|backend-capacity) ;;
  *) echo "AUTH_MODE must be session or backend-capacity (got: $AUTH_MODE)." >&2; exit 2 ;;
esac
HOLD_SECONDS="${HOLD_SECONDS:-60}"
RAMP_SECONDS="${RAMP_SECONDS:-15}"
SLEEP_SECONDS="${SLEEP_SECONDS:-0.01}"
WARMUP_SECONDS="${WARMUP_SECONDS:-20}"
COOLDOWN_SECONDS="${COOLDOWN_SECONDS:-10}"
RUN_LABEL="${RUN_LABEL:-$(date +%Y%m%d-%H%M%S)}"
# Anchor default artifacts to perf_load_testing, not to the caller's current directory.
# The README invokes this script both from the project root and from perf_load_testing.
RESULT_BASE="${RESULT_BASE:-$PERF_ROOT/results/getPatientList-db}"
RESULT_ROOT="${RESULT_ROOT:-$RESULT_BASE/$RUN_LABEL}"
K6_BIN="${K6_BIN:-}"
BACKEND_PID="${BACKEND_PID:-}"
BACKEND_LOG_FILE="${BACKEND_LOG_FILE:-}"
REQUIRE_TIMING_LOGS="${REQUIRE_TIMING_LOGS:-1}"
BACKEND_TIMING_ENV_CONFIRMED="${BACKEND_TIMING_ENV_CONFIRMED:-0}"
TIMING_TAIL_STARTUP_DELAY_SECONDS="${TIMING_TAIL_STARTUP_DELAY_SECONDS:-0.25}"
PROCESS_METRICS_INTERVAL_SECONDS="${PROCESS_METRICS_INTERVAL_SECONDS:-1}"
DB_METRICS_INTERVAL_SECONDS="${DB_METRICS_INTERVAL_SECONDS:-5}"
DB_SERVER="${DB_SERVER:-}"
DB_NAME="${DB_NAME:-}"
DB_LOGIN="${DB_LOGIN:-}"
POOL_SIZE="${POOL_SIZE:-10}"
LOADS="${LOADS:-10 25 50 100 250 500 1000}"
read -r -a LOAD_ARRAY <<< "$LOADS"
PROCESS_COLLECTOR="$PERF_ROOT/ops/collect-process-metrics.sh"
DB_COLLECTOR="$PERF_ROOT/db/collect-db-metrics.sh"
TIMING_SUMMARIZER="$PERF_ROOT/ops/summarize-db-timings.py"

resolve_k6() {
  if [[ -n "$K6_BIN" && -x "$K6_BIN" ]]; then printf '%s\n' "$K6_BIN"; return; fi
  if command -v k6 >/dev/null 2>&1; then command -v k6; return; fi
  if [[ -x "$SCRIPT_DIR/k6" ]]; then printf '%s\n' "$SCRIPT_DIR/k6"; return; fi
  echo "k6 not found. Install it or set K6_BIN=/path/to/k6." >&2
  exit 2
}

require_env() {
  local name="$1"
  if [[ -z "${!name:-}" ]]; then echo "Missing required environment variable: $name" >&2; exit 2; fi
}

verify_timing_environment() {
  local pid="$1"
  local environment_dump=""

  if [[ "$BACKEND_TIMING_ENV_CONFIRMED" == "1" ]]; then
    echo "Timing environment: accepted explicit operator confirmation."
    return 0
  fi

  if [[ -r "/proc/$pid/environ" ]]; then
    environment_dump="$(tr '\0' '\n' < "/proc/$pid/environ")"
  elif [[ "$(uname -s)" == "Darwin" ]]; then
    # Do not print the environment: it may contain unrelated credentials.
    environment_dump="$(ps eww -p "$pid" -o command= 2>/dev/null || true)"
  else
    echo "Cannot inspect the environment of backend PID $pid on this platform." >&2
    echo "Start it with perf_load_testing/ops/start-backend-with-db-timing.sh, or set BACKEND_TIMING_ENV_CONFIRMED=1 only after independently verifying its startup environment." >&2
    return 1
  fi

  if grep -Eiq '(^|[[:space:]])EZF_DB_TIMING=(1|true|yes|on)([[:space:]]|$)' <<< "$environment_dump"; then
    echo "Timing environment: EZF_DB_TIMING is enabled in backend PID $pid."
    return 0
  fi

  echo "EZF_DB_TIMING=1 is not present in backend PID $pid's startup environment." >&2
  echo "Restart the backend with perf_load_testing/ops/start-backend-with-db-timing.sh; setting the variable in the k6/runner shell is not sufficient." >&2
  return 1
}

require_timing_records() {
  local log_file="$1"
  local missing=0
  local marker count

  for marker in PATIENT_TIMING DB_QUERY_TIMING DB_POOL_TIMING; do
    count="$(grep -c "$marker" "$log_file" 2>/dev/null || true)"
    if [[ "${count:-0}" -gt 0 ]]; then
      printf '  %-18s %s record(s)\n' "$marker" "$count"
    else
      printf '  MISSING: %s\n' "$marker" >&2
      missing=1
    fi
  done

  if (( missing != 0 )); then
    echo "Required timing records are missing from: $log_file" >&2
    echo "Timing component diagnostics from the full backend application log:" >&2
    if [[ -n "$BACKEND_LOG_FILE" && -f "$BACKEND_LOG_FILE" ]]; then
      if ! grep 'DB_TIMING_CONFIG' "$BACKEND_LOG_FILE" | tail -n 12 >&2; then
        echo "  No DB_TIMING_CONFIG diagnostics found. The running binary/plugins may predate this diagnostic change, or these components did not execute." >&2
      fi
    else
      echo "  BACKEND_LOG_FILE is not readable." >&2
    fi
    echo "If a component says enabled=false, restart it with EZF_DB_TIMING=1. If a component has no diagnostic, rebuild/redeploy that component and verify this BASE_URL reaches this backend process." >&2
    return 1
  fi
}

K6="$(resolve_k6)"
command -v jq >/dev/null 2>&1 || { echo "jq is required." >&2; exit 2; }
command -v python3 >/dev/null 2>&1 || { echo "python3 is required for timing summary extraction." >&2; exit 2; }
if [[ "$AUTH_MODE" == "session" ]]; then
  if [[ -z "${SID_TOKEN:-}" && -z "${SID_TOKENS:-}" && -z "${SID_TOKENS_FILE:-}" ]]; then
    echo "Missing session pool: set SID_TOKENS_FILE, SID_TOKENS, or (only for VUS=1) SID_TOKEN." >&2
    exit 2
  fi
else
  echo "AUTH_MODE=backend-capacity: skipping session pool and Keycloak /isAuthenticated preflight. The server must be a debug build with --features backend-capacity-test, EZF_BACKEND_CAPACITY_TEST=1, and the load generator must connect over loopback." >&2
  python3 - "$BASE_URL" <<'PYLOOPBACK'
import sys
from urllib.parse import urlparse
host = urlparse(sys.argv[1]).hostname
if host not in {"127.0.0.1", "localhost", "::1"}:
    raise SystemExit("AUTH_MODE=backend-capacity requires BASE_URL to use localhost, 127.0.0.1, or ::1; remote targets are refused.")
PYLOOPBACK
fi

if [[ -n "$BACKEND_PID" ]] && ! kill -0 "$BACKEND_PID" 2>/dev/null; then
  echo "BACKEND_PID is set but process $BACKEND_PID is not running." >&2
  exit 2
fi
if [[ -n "$BACKEND_LOG_FILE" && ! -f "$BACKEND_LOG_FILE" ]]; then
  echo "BACKEND_LOG_FILE does not exist: $BACKEND_LOG_FILE" >&2
  exit 2
fi
case "$REQUIRE_TIMING_LOGS" in
  1|true|yes|on)
    [[ -n "$BACKEND_PID" ]] || { echo "BACKEND_PID is required when REQUIRE_TIMING_LOGS=1." >&2; exit 2; }
    [[ -n "$BACKEND_LOG_FILE" ]] || { echo "BACKEND_LOG_FILE is required when REQUIRE_TIMING_LOGS=1." >&2; exit 2; }
    verify_timing_environment "$BACKEND_PID" || exit 2
    ;;
  0|false|no|off) ;;
  *) echo "REQUIRE_TIMING_LOGS must be 1 or 0 (got: $REQUIRE_TIMING_LOGS)." >&2; exit 2 ;;
esac
if [[ -n "$DB_SERVER" || -n "$DB_NAME" ]]; then
  : "${DB_SERVER:?Set DB_SERVER when enabling SQL DMV collection}"
  : "${DB_NAME:?Set DB_NAME when enabling SQL DMV collection}"
  command -v sqlcmd >/dev/null 2>&1 || { echo "sqlcmd is required when DB_SERVER/DB_NAME are set." >&2; exit 2; }
fi

mkdir -p "$RESULT_ROOT"
echo "Run label: $RUN_LABEL"
echo "Results directory: $RESULT_ROOT"
if [[ -n "$BACKEND_LOG_FILE" ]]; then
  echo "Backend application timing log: $BACKEND_LOG_FILE"
fi
MATRIX="$RESULT_ROOT/matrix.csv"
TIMING_SUMMARY="$RESULT_ROOT/timing-summary.csv"
printf 'run_label,vus,total_requests,rps,p50_ms,p95_ms,p99_ms,failed_rate,status_200,status_401,status_403,status_429,status_500,status_503,other_status,cpu_avg_pct,rss_avg_mb,rss_max_mb,threads_avg,threads_max,pool_active_avg,pool_active_max,pool_capacity,pool_util_avg_pct,pool_util_p95_pct,pool_util_max_pct,db_sessions_avg,db_sessions_max,db_running_requests_avg,db_running_requests_max,db_cpu_ms_avg,db_wait_ms_avg,db_max_elapsed_ms_max,sql_sessions_pool_ratio_avg_pct,timing_status\n' > "$MATRIX"
printf 'run_label,vus,event,metric,count,mean,p50,p95,p99,max\n' > "$TIMING_SUMMARY"

MAX_VUS=0
for configured_vus in "${LOAD_ARRAY[@]}"; do
  if [[ ! "$configured_vus" =~ ^[0-9]+$ ]] || (( configured_vus < 1 )); then
    echo "Invalid LOADS entry: $configured_vus (expected positive integers)." >&2
    exit 2
  fi
  if (( configured_vus > MAX_VUS )); then MAX_VUS="$configured_vus"; fi
done

# Validate independent session cookies for the regular E2E path. The explicit backend-capacity
# profile is a compile-time + runtime gated synthetic principal in UserApi and must not perform
# this Keycloak-backed preflight.
if [[ "$AUTH_MODE" == "session" ]]; then
  if ! SESSION_PREFLIGHT_VUS="$MAX_VUS" BASE_URL="$BASE_URL" \
    "$K6" run --summary-export "$RESULT_ROOT/session-preflight.json" \
    "$SCRIPT_DIR/session-preflight.js" > "$RESULT_ROOT/session-preflight.log" 2>&1; then
    echo "Session preflight failed; no load test was started. See $RESULT_ROOT/session-preflight.log" >&2
    tail -n 80 "$RESULT_ROOT/session-preflight.log" >&2 || true
    exit 2
  fi
  grep 'Session preflight passed:' "$RESULT_ROOT/session-preflight.log" || true
fi

if (( WARMUP_SECONDS > 0 )); then
  echo "=== warm-up @ 10 VUs for ${WARMUP_SECONDS}s (not included in matrix) ==="
  if ! AUTH_MODE="$AUTH_MODE" SESSION_PREFLIGHT_DONE=1 VUS=10 HOLD_SECONDS="$WARMUP_SECONDS" RAMP_SECONDS=5 SLEEP_SECONDS="$SLEEP_SECONDS" \
    BASE_URL="$BASE_URL" "$K6" run "$SCRIPT_DIR/getpatient-db.js" > "$RESULT_ROOT/warmup.log" 2>&1; then
    echo "Warm-up failed; no measured stages were started. See $RESULT_ROOT/warmup.log" >&2
    tail -n 80 "$RESULT_ROOT/warmup.log" >&2 || true
    exit 4
  fi
  sleep "$COOLDOWN_SECONDS"
fi

for vus in "${LOAD_ARRAY[@]}"; do
  summary="$RESULT_ROOT/${vus}.json"
  log="$RESULT_ROOT/${vus}.log"
  process_csv="$RESULT_ROOT/process-${vus}.csv"
  process_log="$RESULT_ROOT/process-${vus}.collector.log"
  db_csv="$RESULT_ROOT/db-${vus}.csv"
  db_log="$RESULT_ROOT/db-${vus}.collector.log"
  timing_log="$RESULT_ROOT/timing-${vus}.log"
  timing_raw_log="$RESULT_ROOT/timing-${vus}.raw.log"
  timing_tail_log="$RESULT_ROOT/timing-${vus}.tail.log"
  process_pid=""
  db_pid=""
  timing_capture_pid=""
  timing_stage_ok=1
  timing_status="not_configured"

  stop_collector() {
    local pid="${1:-}"
    if [[ -n "$pid" ]]; then
      kill "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
  }

  # Follow the actual application log while k6 runs. A byte offset + tail -c can
  # miss records when the logger rotates/reopens the file; live tailing also makes
  # it explicit that the captured records belong to this load stage.
  if [[ -n "$BACKEND_LOG_FILE" ]]; then
    : > "$timing_raw_log"
    : > "$timing_log"
    : > "$timing_tail_log"
    tail -n 0 -F "$BACKEND_LOG_FILE" > "$timing_raw_log" 2> "$timing_tail_log" &
    timing_capture_pid=$!
    sleep "$TIMING_TAIL_STARTUP_DELAY_SECONDS"
    if ! kill -0 "$timing_capture_pid" 2>/dev/null; then
      echo "Timing log follower did not remain running; see $timing_tail_log" >&2
      timing_stage_ok=0
      timing_status="capture_failed"
    fi
  fi

  if [[ -n "$BACKEND_PID" ]]; then
    PID="$BACKEND_PID" \
      DURATION_SECONDS="$((2 * RAMP_SECONDS + HOLD_SECONDS + 20))" \
      INTERVAL_SECONDS="$PROCESS_METRICS_INTERVAL_SECONDS" \
      OUTPUT="$process_csv" \
      "$PROCESS_COLLECTOR" >"$process_log" 2>&1 &
    process_pid=$!
  fi

  if [[ -n "$DB_SERVER" ]]; then
    DB_SERVER="$DB_SERVER" DB_NAME="$DB_NAME" DB_LOGIN="$DB_LOGIN" \
      POOL_SIZE="$POOL_SIZE" \
      DURATION_SECONDS="$((2 * RAMP_SECONDS + HOLD_SECONDS + 20))" \
      INTERVAL_SECONDS="$DB_METRICS_INTERVAL_SECONDS" \
      OUTPUT="$db_csv" \
      "$DB_COLLECTOR" >"$db_log" 2>&1 &
    db_pid=$!
  fi

  echo "=== getPatientList @ ${vus} VUs (run=${RUN_LABEL}) ==="
  rm -f "$summary"
  if AUTH_MODE="$AUTH_MODE" SESSION_PREFLIGHT_DONE=1 TARGET_ENDPOINT=getPatientList \
    BASE_URL="$BASE_URL" \
    VUS="$vus" \
    HOLD_SECONDS="$HOLD_SECONDS" \
    RAMP_SECONDS="$RAMP_SECONDS" \
    SLEEP_SECONDS="$SLEEP_SECONDS" \
    "$K6" run --summary-export "$summary" "$SCRIPT_DIR/getpatient-db.js" >"$log" 2>&1; then
    stop_collector "$process_pid"
    stop_collector "$db_pid"
    stop_collector "$timing_capture_pid"
  else
    status=$?
    stop_collector "$process_pid"
    stop_collector "$db_pid"
    stop_collector "$timing_capture_pid"
    if [[ -s "$summary" ]] && jq -e '(.metrics.status_401.values.count // .metrics.status_401.count // 0) > 0' "$summary" >/dev/null 2>&1; then
      echo "k6 stopped after HTTP 401 at ${vus} VUs; preserving partial metrics and stopping the matrix after this stage." >&2
    else
      echo "k6 failed at ${vus} VUs; see $log" >&2
      exit "$status"
    fi
  fi

  if [[ -n "$BACKEND_LOG_FILE" ]]; then
    # Keep only structured timing lines for the per-stage file; retain the raw tail
    # and tail diagnostics too, so any mismatch can be inspected after the run.
    grep -E 'PATIENT_TIMING|DB_QUERY_TIMING|DB_POOL_TIMING|DB_POOL_SNAPSHOT' "$timing_raw_log" > "$timing_log" || true
    if [[ "$REQUIRE_TIMING_LOGS" =~ ^(1|true|yes|on)$ ]]; then
      echo "Timing-record verification for ${vus} VUs (captured live from backend log):"
      if ! require_timing_records "$timing_log"; then
        timing_stage_ok=0
        timing_status="missing_markers"
      fi
    fi

    if python3 "$TIMING_SUMMARIZER" "$timing_log" --label "$RUN_LABEL" --vus "$vus" --output "$TIMING_SUMMARY"; then
      summary_has_rows="$(python3 - "$TIMING_SUMMARY" "$RUN_LABEL" "$vus" <<'PYTIMINGCHECK'
import csv
import sys
from pathlib import Path
path, label, load = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
with path.open(newline="", encoding="utf-8") as stream:
    rows = csv.DictReader(stream)
    found = any(row.get("run_label") == label and row.get("vus") == load for row in rows)
print("1" if found else "0")
PYTIMINGCHECK
)"
      if [[ "$summary_has_rows" == "1" ]]; then
        if [[ "$timing_stage_ok" == "1" ]]; then timing_status="ok"; fi
      else
        echo "Timing lines were captured, but no numeric timing metrics were parsed for $vus VUs." >&2
        echo "Captured log: $timing_log; raw tail: $timing_raw_log; tail diagnostics: $timing_tail_log" >&2
        timing_stage_ok=0
        if [[ "$timing_status" == "not_configured" || "$timing_status" == "ok" ]]; then
          timing_status="unparsed"
        fi
      fi
    else
      echo "Timing summarizer failed for $vus VUs; see $timing_log." >&2
      timing_stage_ok=0
      timing_status="summary_failed"
    fi
  else
    : > "$timing_log"
  fi

  # k6 summary metric fields differ by version: some place statistics under .values,
  # while other versions write them directly under .metrics.<name>. Support both.
  metric_field() {
    local metric="$1" field="$2"
    jq -r --arg metric "$metric" --arg field "$field" \
      '(.metrics[$metric].values[$field] // .metrics[$metric][$field] // 0)' "$summary"
  }

  total="$(metric_field target_requests count)"
  rps="$(metric_field target_requests rate)"
  p50="$(metric_field getpatient_duration med)"
  p95="$(metric_field getpatient_duration 'p(95)')"
  p99="$(metric_field getpatient_duration 'p(99)')"
  # Rate metrics have used both .values.rate and .value across k6 summary formats.
  failed="$(jq -r '(.metrics.http_req_failed.values.rate // .metrics.http_req_failed.rate // .metrics.http_req_failed.value // 0)' "$summary")"
  s200="$(metric_field status_200 count)"
  s401="$(metric_field status_401 count)"
  s403="$(metric_field status_403 count)"
  s429="$(metric_field status_429 count)"
  s500="$(metric_field status_500 count)"
  s503="$(metric_field status_503 count)"
  other="$(metric_field other_status count)"

  cpu_avg="NA"; rss_avg_mb="NA"; rss_max_mb="NA"; threads_avg="NA"; threads_max="NA"
  if [[ -s "$process_csv" ]]; then
    read -r cpu_avg rss_avg_mb rss_max_mb threads_avg threads_max < <(
      awk -F, 'NR > 1 && $3 != "" && $4 != "" && $5 != "" {
        cpu += $3; rss += $4; threads += $5; n++;
        if ($4 > maxrss) maxrss = $4;
        if ($5 > maxthreads) maxthreads = $5;
      } END {
        if (n > 0) printf "%.2f %.2f %.2f %.2f %.0f\n", cpu/n, rss/n/1024, maxrss/1024, threads/n, maxthreads;
      }' "$process_csv"
    ) || true
  fi

  pool_active_avg="NA"; pool_active_max="NA"; pool_capacity="NA"
  pool_util_avg="NA"; pool_util_p95="NA"; pool_util_max="NA"
  if [[ -s "$TIMING_SUMMARY" ]]; then
    read -r pool_active_avg pool_active_max pool_capacity pool_util_avg pool_util_p95 pool_util_max < <(
      python3 - "$TIMING_SUMMARY" "$RUN_LABEL" "$vus" <<'PYSUMMARY'
import csv
import sys
from pathlib import Path

path, label, load = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
result = {
    "active_mean": "NA", "active_max": "NA", "capacity_mean": "NA",
    "util_mean": "NA", "util_p95": "NA", "util_max": "NA",
}
with path.open(newline="", encoding="utf-8") as stream:
    for row in csv.DictReader(stream):
        if row["run_label"] != label or row["vus"] != load or row["event"] != "DB_POOL_SNAPSHOT:snapshot":
            continue
        if row["metric"] == "active":
            result["active_mean"], result["active_max"] = row["mean"], row["max"]
        elif row["metric"] == "capacity":
            result["capacity_mean"] = row["mean"]
        elif row["metric"] == "utilization_pct":
            result["util_mean"], result["util_p95"], result["util_max"] = row["mean"], row["p95"], row["max"]
print(" ".join(result[key] for key in ("active_mean", "active_max", "capacity_mean", "util_mean", "util_p95", "util_max")))
PYSUMMARY
    )
  fi

  db_sessions_avg="NA"; db_sessions_max="NA"; db_requests_avg="NA"; db_requests_max="NA"
  db_cpu_avg="NA"; db_wait_avg="NA"; db_elapsed_max="NA"; sql_pool_ratio_avg="NA"
  if [[ -s "$db_csv" ]]; then
    read -r db_sessions_avg db_sessions_max db_requests_avg db_requests_max db_cpu_avg db_wait_avg db_elapsed_max sql_pool_ratio_avg < <(
      awk -F, -v pool="$POOL_SIZE" 'NR > 1 && $2 != "" {
        sessions += $2; if ($2 > max_sessions) max_sessions = $2;
        requests += $3; if ($3 > max_requests) max_requests = $3;
        cpu += $4; wait += $5; if ($6 > max_elapsed) max_elapsed = $6;
        if (pool > 0) ratio += 100 * $2 / pool;
        n++;
      } END { if (n > 0) printf "%.2f %.0f %.2f %.0f %.2f %.2f %.0f %.2f\n", sessions/n, max_sessions, requests/n, max_requests, cpu/n, wait/n, max_elapsed, (pool > 0 ? ratio/n : 0); }' "$db_csv"
    ) || true
  fi

  # Use a CSV writer for correct quoting of labels/fields; LC_NUMERIC=C above keeps
  # values generated by awk dot-decimal regardless of the host locale.
  python3 - "$MATRIX" \
    "$RUN_LABEL" "$vus" "$total" "$rps" "$p50" "$p95" "$p99" "$failed" \
    "$s200" "$s401" "$s403" "$s429" "$s500" "$s503" "$other" \
    "$cpu_avg" "$rss_avg_mb" "$rss_max_mb" "$threads_avg" "$threads_max" \
    "$pool_active_avg" "$pool_active_max" "$pool_capacity" "$pool_util_avg" "$pool_util_p95" "$pool_util_max" \
    "$db_sessions_avg" "$db_sessions_max" "$db_requests_avg" "$db_requests_max" \
    "$db_cpu_avg" "$db_wait_avg" "$db_elapsed_max" "$sql_pool_ratio_avg" "$timing_status" <<'PYCSV'
import csv
import sys
from pathlib import Path

with Path(sys.argv[1]).open("a", newline="", encoding="utf-8") as stream:
    csv.writer(stream, lineterminator="\n").writerow(sys.argv[2:])
PYCSV

  if [[ "$s401" != "0" ]]; then
    echo "HTTP 401 observed at ${vus} VUs. The partial row was saved to $MATRIX; stopping to avoid a false high-throughput auth-failure loop." >&2
    exit 4
  fi

  if (( COOLDOWN_SECONDS > 0 )); then sleep "$COOLDOWN_SECONDS"; fi
  # Preserve the HTTP/process matrix row even when timing extraction failed, then
  # return non-zero so the missing timing data cannot be mistaken for a valid run.
  if [[ "$REQUIRE_TIMING_LOGS" =~ ^(1|true|yes|on)$ && "$timing_stage_ok" != "1" ]]; then
    echo "Timing extraction failed for ${vus} VUs (status=$timing_status). HTTP results were preserved in $MATRIX." >&2
    exit 3
  fi
done

echo
echo "Completed. Results: $RESULT_ROOT"
echo "  HTTP/process/SQL matrix: $MATRIX"
if [[ -n "$BACKEND_LOG_FILE" ]]; then
  echo "  Detailed backend phase timings: $TIMING_SUMMARY"
else
  echo "  Note: timing-log verification was disabled; set BACKEND_LOG_FILE (the log4rs application log) and BACKEND_PID to require DB_POOL_TIMING, DB_QUERY_TIMING and PATIENT_TIMING records."
fi
if [[ -z "$BACKEND_PID" ]]; then
  echo "  Note: set BACKEND_PID to collect backend CPU/RSS/thread counts."
fi
if [[ -z "$DB_SERVER" ]]; then
  echo "  Note: set DB_SERVER and DB_NAME to collect SQL Server DMV samples. Actual pool occupancy comes from DB_POOL_SNAPSHOT log records."
fi
