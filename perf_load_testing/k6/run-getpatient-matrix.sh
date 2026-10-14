#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${BASE_URL:-http://127.0.0.1:8081}"
HOLD_SECONDS="${HOLD_SECONDS:-60}"
RAMP_SECONDS="${RAMP_SECONDS:-15}"
SLEEP_SECONDS="${SLEEP_SECONDS:-0.01}"
WARMUP_SECONDS="${WARMUP_SECONDS:-20}"
COOLDOWN_SECONDS="${COOLDOWN_SECONDS:-10}"
RUN_LABEL="${RUN_LABEL:-$(date +%Y%m%d-%H%M%S)}"
RESULT_BASE="${RESULT_BASE:-$(pwd)/results/getPatientList-db}"
RESULT_ROOT="${RESULT_ROOT:-$RESULT_BASE/$RUN_LABEL}"
K6_BIN="${K6_BIN:-}"
BACKEND_PID="${BACKEND_PID:-}"
BACKEND_LOG_FILE="${BACKEND_LOG_FILE:-}"
PROCESS_METRICS_INTERVAL_SECONDS="${PROCESS_METRICS_INTERVAL_SECONDS:-1}"
DB_METRICS_INTERVAL_SECONDS="${DB_METRICS_INTERVAL_SECONDS:-5}"
DB_SERVER="${DB_SERVER:-}"
DB_NAME="${DB_NAME:-}"
DB_LOGIN="${DB_LOGIN:-}"
POOL_SIZE="${POOL_SIZE:-10}"
LOADS="${LOADS:-10 25 50 100 250 500 1000}"
read -r -a LOAD_ARRAY <<< "$LOADS"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PERF_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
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

K6="$(resolve_k6)"
command -v jq >/dev/null 2>&1 || { echo "jq is required." >&2; exit 2; }
command -v python3 >/dev/null 2>&1 || { echo "python3 is required for timing summary extraction." >&2; exit 2; }
if [[ -z "${SID_TOKEN:-}" && -z "${SID_TOKENS:-}" ]]; then
  echo "Missing required environment variable: set SID_TOKEN or SID_TOKENS." >&2
  exit 2
fi

if [[ -n "$BACKEND_PID" ]] && ! kill -0 "$BACKEND_PID" 2>/dev/null; then
  echo "BACKEND_PID is set but process $BACKEND_PID is not running." >&2
  exit 2
fi
if [[ -n "$BACKEND_LOG_FILE" && ! -f "$BACKEND_LOG_FILE" ]]; then
  echo "BACKEND_LOG_FILE does not exist: $BACKEND_LOG_FILE" >&2
  exit 2
fi
if [[ -n "$DB_SERVER" || -n "$DB_NAME" ]]; then
  : "${DB_SERVER:?Set DB_SERVER when enabling SQL DMV collection}"
  : "${DB_NAME:?Set DB_NAME when enabling SQL DMV collection}"
  command -v sqlcmd >/dev/null 2>&1 || { echo "sqlcmd is required when DB_SERVER/DB_NAME are set." >&2; exit 2; }
fi

mkdir -p "$RESULT_ROOT"
MATRIX="$RESULT_ROOT/matrix.csv"
TIMING_SUMMARY="$RESULT_ROOT/timing-summary.csv"
printf 'run_label,vus,total_requests,rps,p50_ms,p95_ms,p99_ms,failed_rate,status_200,status_401,status_403,status_429,status_500,status_503,other_status,cpu_avg_pct,rss_avg_mb,rss_max_mb,threads_avg,threads_max,pool_active_avg,pool_active_max,pool_capacity,pool_util_avg_pct,pool_util_p95_pct,pool_util_max_pct,db_sessions_avg,db_sessions_max,db_running_requests_avg,db_running_requests_max,db_cpu_ms_avg,db_wait_ms_avg,db_max_elapsed_ms_max,sql_sessions_pool_ratio_avg_pct\n' > "$MATRIX"
printf 'run_label,vus,event,metric,count,mean,p50,p95,p99,max\n' > "$TIMING_SUMMARY"

if (( WARMUP_SECONDS > 0 )); then
  echo "=== warm-up @ 10 VUs for ${WARMUP_SECONDS}s (not included in matrix) ==="
  VUS=10 HOLD_SECONDS="$WARMUP_SECONDS" RAMP_SECONDS=5 SLEEP_SECONDS="$SLEEP_SECONDS" \
    BASE_URL="$BASE_URL" "$K6" run "$SCRIPT_DIR/getpatient-db.js" > "$RESULT_ROOT/warmup.log" 2>&1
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
  process_pid=""
  db_pid=""
  log_offset=0

  stop_collector() {
    local pid="${1:-}"
    if [[ -n "$pid" ]]; then
      kill "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
  }

  if [[ -n "$BACKEND_LOG_FILE" ]]; then
    log_offset="$(wc -c < "$BACKEND_LOG_FILE" | tr -d ' ')"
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
  if TARGET_ENDPOINT=getPatientList \
    BASE_URL="$BASE_URL" \
    VUS="$vus" \
    HOLD_SECONDS="$HOLD_SECONDS" \
    RAMP_SECONDS="$RAMP_SECONDS" \
    SLEEP_SECONDS="$SLEEP_SECONDS" \
    "$K6" run --summary-export "$summary" "$SCRIPT_DIR/getpatient-db.js" >"$log" 2>&1; then
    stop_collector "$process_pid"
    stop_collector "$db_pid"
  else
    status=$?
    stop_collector "$process_pid"
    stop_collector "$db_pid"
    echo "k6 failed at ${vus} VUs; see $log" >&2
    exit "$status"
  fi

  if [[ -n "$BACKEND_LOG_FILE" ]]; then
    # Backend log should be append-only during a run; collect only lines added in this stage.
    tail -c +$((log_offset + 1)) "$BACKEND_LOG_FILE" > "$timing_log"
    python3 "$TIMING_SUMMARIZER" "$timing_log" --label "$RUN_LABEL" --vus "$vus" --output "$TIMING_SUMMARY"
  else
    : > "$timing_log"
  fi

  total="$(jq -r '.metrics.getpatient_duration.values.count // 0' "$summary")"
  rps="$(jq -r '.metrics.http_reqs.values.rate // 0' "$summary")"
  p50="$(jq -r '.metrics.getpatient_duration.values.med // 0' "$summary")"
  p95="$(jq -r '.metrics.getpatient_duration.values["p(95)"] // 0' "$summary")"
  p99="$(jq -r '.metrics.getpatient_duration.values["p(99)"] // 0' "$summary")"
  failed="$(jq -r '.metrics.http_req_failed.values.rate // 0' "$summary")"
  s200="$(jq -r '.metrics.status_200.values.count // 0' "$summary")"
  s401="$(jq -r '.metrics.status_401.values.count // 0' "$summary")"
  s403="$(jq -r '.metrics.status_403.values.count // 0' "$summary")"
  s429="$(jq -r '.metrics.status_429.values.count // 0' "$summary")"
  s500="$(jq -r '.metrics.status_500.values.count // 0' "$summary")"
  s503="$(jq -r '.metrics.status_503.values.count // 0' "$summary")"
  other="$(jq -r '.metrics.other_status.values.count // 0' "$summary")"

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
    )
  fi

  pool_active_avg="NA"; pool_active_max="NA"; pool_capacity="NA"
  pool_util_avg="NA"; pool_util_p95="NA"; pool_util_max="NA"
  if [[ -s "$TIMING_SUMMARY" ]]; then
    read -r pool_active_avg pool_active_max pool_capacity pool_util_avg pool_util_p95 pool_util_max < <(
      awk -F, -v label="$RUN_LABEL" -v vus="$vus" '
        BEGIN { active_avg="NA"; active_max="NA"; capacity="NA"; util_avg="NA"; util_p95="NA"; util_max="NA" }
        NR > 1 && $1 == label && $2 == vus && $3 == "DB_POOL_SNAPSHOT:snapshot" {
          if ($4 == "active") { active_avg=$6; active_max=$10 }
          if ($4 == "capacity") capacity=$6
          if ($4 == "utilization_pct") { util_avg=$6; util_p95=$8; util_max=$10 }
        }
        END { printf "%s %s %s %s %s %s\n", active_avg, active_max, capacity, util_avg, util_p95, util_max }
      ' "$TIMING_SUMMARY"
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
    )
  fi

  printf '%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s\n' \
    "$RUN_LABEL" "$vus" "$total" "$rps" "$p50" "$p95" "$p99" "$failed" \
    "$s200" "$s401" "$s403" "$s429" "$s500" "$s503" "$other" \
    "$cpu_avg" "$rss_avg_mb" "$rss_max_mb" "$threads_avg" "$threads_max" \
    "$pool_active_avg" "$pool_active_max" "$pool_capacity" "$pool_util_avg" "$pool_util_p95" "$pool_util_max" \
    "$db_sessions_avg" "$db_sessions_max" "$db_requests_avg" "$db_requests_max" \
    "$db_cpu_avg" "$db_wait_avg" "$db_elapsed_max" "$sql_pool_ratio_avg" >> "$MATRIX"

  if (( COOLDOWN_SECONDS > 0 )); then sleep "$COOLDOWN_SECONDS"; fi
done

echo
echo "Completed. Results: $RESULT_ROOT"
echo "  HTTP/process/SQL matrix: $MATRIX"
if [[ -n "$BACKEND_LOG_FILE" ]]; then
  echo "  Detailed backend phase timings: $TIMING_SUMMARY"
else
  echo "  Note: set BACKEND_LOG_FILE to the append-only backend log to summarize DB_POOL_TIMING, DB_QUERY_TIMING and PATIENT_TIMING records."
fi
if [[ -z "$BACKEND_PID" ]]; then
  echo "  Note: set BACKEND_PID to collect backend CPU/RSS/thread counts."
fi
if [[ -z "$DB_SERVER" ]]; then
  echo "  Note: set DB_SERVER and DB_NAME to collect SQL Server DMV samples. Actual pool occupancy comes from DB_POOL_SNAPSHOT log records."
fi
