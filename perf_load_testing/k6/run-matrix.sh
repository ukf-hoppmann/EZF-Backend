#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${BASE_URL:-http://127.0.0.1:8081}"
HOLD_SECONDS="${HOLD_SECONDS:-60}"
RAMP_SECONDS="${RAMP_SECONDS:-15}"
SLEEP_SECONDS="${SLEEP_SECONDS:-0.01}"
RESULT_ROOT="${RESULT_ROOT:-$(pwd)/results}"
BACKEND_PID="${BACKEND_PID:-}"
PROCESS_METRICS_INTERVAL_SECONDS="${PROCESS_METRICS_INTERVAL_SECONDS:-1}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
PROCESS_COLLECTOR="$REPO_ROOT/ops/collect-process-metrics.sh"
export LC_ALL=C

# Set K6_BIN explicitly when k6 is installed outside PATH, e.g.
#   export K6_BIN=/opt/k6/k6
K6_BIN="${K6_BIN:-}"

LOADS=(100 250 500 1000)

CORE_ENDPOINTS=(
  getPatientList
  getTableRowCount
  persistPatient
  isAuthenticated
  auth-refresh
)

PROCESS_READ_ENDPOINTS=(
  getProcessListById
  getProcessById
  getFormById
  getRecursiveFormById
  getFieldExtension
  getViewByProcessIdRowCount
  getViewByProcessId
)

PROCESS_WRITE_ENDPOINTS=(
  persistProcessTemplate
  persistProcessForm
  persistRecursiveProcessForm
  exportDataset
  importDataset
)

VARIANT_ENDPOINTS=(
  getSnvCache
  loadSnvData
  filterSnvData
)

if [[ -n "${ENDPOINTS:-}" ]]; then
  read -r -a TARGETS <<< "$ENDPOINTS"
else
  TARGETS=("${CORE_ENDPOINTS[@]}" "${PROCESS_READ_ENDPOINTS[@]}" "${VARIANT_ENDPOINTS[@]}")
  if [[ "${ENABLE_MUTATING_ENDPOINTS:-0}" == "1" ]]; then
    TARGETS+=("${PROCESS_WRITE_ENDPOINTS[@]}")
  fi
fi

mkdir -p "$RESULT_ROOT"

if [[ -n "$BACKEND_PID" ]] && ! kill -0 "$BACKEND_PID" 2>/dev/null; then
  echo "BACKEND_PID is set but process $BACKEND_PID is not running." >&2
  exit 2
fi

resolve_k6() {
  if [[ -n "$K6_BIN" ]]; then
    if [[ ! -x "$K6_BIN" ]]; then
      echo "K6_BIN is set but is not executable: $K6_BIN" >&2
      exit 2
    fi
    printf '%s\n' "$K6_BIN"
    return
  fi

  if command -v k6 >/dev/null 2>&1; then
    command -v k6
    return
  fi

  for candidate in \
    "$SCRIPT_DIR/k6" \
    "$SCRIPT_DIR/.bin/k6" \
    "$REPO_ROOT/.bin/k6"; do
    if [[ -x "$candidate" ]]; then
      printf '%s\n' "$candidate"
      return
    fi
  done

  cat >&2 <<'MSG'
k6 was not found.

Install k6 and retry. Official installation methods:
  Debian/Ubuntu:  ./install-k6.sh
  Fedora/RHEL:    ./install-k6.sh
  macOS:          brew install k6
  Windows/WSL:    use the Linux instructions inside WSL, or install k6 natively.
  Docker:         install Docker and either expose k6 via PATH or set K6_BIN to a local binary.

Or point the runner directly at an existing binary:
  export K6_BIN=/path/to/k6

Verify with:
  "$REPO_ROOT/install-k6.sh" --check
MSG
  exit 2
}

K6="$(resolve_k6)"

command -v jq >/dev/null 2>&1 || {
  echo "jq is required to parse k6 summary JSON. Install jq and retry." >&2
  exit 2
}

if ! "$K6" version >/dev/null 2>&1; then
  echo "Unable to execute k6 binary: $K6" >&2
  exit 2
fi

require_env() {
  local name="$1"
  if [[ -z "${!name:-}" ]]; then
    echo "Missing required environment variable: $name" >&2
    exit 2
  fi
}

if printf '%s\n' "${TARGETS[@]}" | grep -qx 'auth-refresh'; then
  require_env REFRESH_SID_TOKEN
else
  require_env SID_TOKEN
fi

if printf '%s\n' "${TARGETS[@]}" | grep -qx 'persistPatient'; then
  require_env PERSIST_PATIENT_BODY_FILE
fi

if [[ "${ENABLE_MUTATING_ENDPOINTS:-0}" == "1" ]]; then
  : "${PT_TEMPLATE_BODY_FILE:=$SCRIPT_DIR/../fixtures/persist-process-template.json}"
  : "${PT_FORM_BODY_FILE:=$SCRIPT_DIR/../fixtures/persist-process-form.json}"
  : "${PT_RECURSIVE_FORM_BODY_FILE:=$SCRIPT_DIR/../fixtures/persist-recursive-process-form.json}"
  export PT_TEMPLATE_BODY_FILE PT_FORM_BODY_FILE PT_RECURSIVE_FORM_BODY_FILE
fi

echo "k6=$K6"
echo "BASE_URL=$BASE_URL"
echo "LOADS=${LOADS[*]}"
echo "TARGETS=${TARGETS[*]}"
echo "RESULT_ROOT=$RESULT_ROOT"
echo

for target in "${TARGETS[@]}"; do
  mkdir -p "$RESULT_ROOT/$target"
  matrix="$RESULT_ROOT/$target/matrix.csv"

  printf 'endpoint,vus,p50_ms,p95_ms,p99_ms,total_requests,throughput_rps,failed_rate,plugin_rejection_responses,overload_503s,api_dispatch_rejections,plugin_host_overload_responses,dispatch_tasks_inferred,dispatch_tasks_admitted_snapshot_max,dispatch_tasks_started_snapshot_max,dispatch_rejections_snapshot_max,dispatch_active_snapshot_max,dispatch_max_active_snapshot_max,server_5xx,cpu_avg_pct,rss_avg_mb,rss_max_mb,threads_avg,threads_max\n' > "$matrix"

  for vus in "${LOADS[@]}"; do
    summary="$RESULT_ROOT/$target/${vus}.json"
    log="$RESULT_ROOT/$target/${vus}.log"
    process_csv="$RESULT_ROOT/$target/process-${vus}.csv"
    collector_log="$RESULT_ROOT/$target/process-${vus}.log"
    collector_pid=""

    stop_process_collector() {
      if [[ -n "$collector_pid" ]]; then
        kill "$collector_pid" 2>/dev/null || true
        wait "$collector_pid" 2>/dev/null || true
        collector_pid=""
      fi
    }

    if [[ -n "$BACKEND_PID" ]]; then
      PID="$BACKEND_PID" \
      DURATION_SECONDS="$((2 * RAMP_SECONDS + HOLD_SECONDS + 10))" \
      INTERVAL_SECONDS="$PROCESS_METRICS_INTERVAL_SECONDS" \
      OUTPUT="$process_csv" \
        "$PROCESS_COLLECTOR" >"$collector_log" 2>&1 &
      collector_pid=$!
    fi

    echo "=== ${target} @ ${vus} VUs ==="

    if TARGET_ENDPOINT="$target" \
      BASE_URL="$BASE_URL" \
      VUS="$vus" \
      HOLD_SECONDS="$HOLD_SECONDS" \
      RAMP_SECONDS="$RAMP_SECONDS" \
      SLEEP_SECONDS="$SLEEP_SECONDS" \
      "$K6" run \
        --summary-export "$summary" \
        "$SCRIPT_DIR/endpoint.js" \
        >"$log" 2>&1; then
      stop_process_collector
    else
      status=$?
      stop_process_collector
      echo "k6 failed for ${target} @ ${vus} VUs; see $log" >&2
      exit "$status"
    fi

    p50="$(jq -r '.metrics.endpoint_duration.values.med // 0' "$summary")"
    p95="$(jq -r '.metrics.endpoint_duration.values["p(95)"] // 0' "$summary")"
    p99="$(jq -r '.metrics.endpoint_duration.values["p(99)"] // 0' "$summary")"
    total="$(jq -r '.metrics.endpoint_duration.values.count // 0' "$summary")"
    throughput="$(jq -r '.metrics.target_requests.values.rate // 0' "$summary")"
    failed="$(jq -r '.metrics.http_req_failed.values.rate // 0' "$summary")"
    rejected="$(jq -r '.metrics.plugin_rejection_responses.values.count // 0' "$summary")"
    overload="$(jq -r '.metrics.overload_responses.values.count // 0' "$summary")"
    errors5xx="$(jq -r '.metrics.server_error_responses.values.count // 0' "$summary")"
    api_gate_rejected="$(jq -r '.metrics.api_dispatch_rejections.values.count // 0' "$summary")"
    host_overload="$(jq -r '.metrics.plugin_host_overload_responses.values.count // 0' "$summary")"
    dispatch_tasks="$(jq -r '.metrics.dispatch_tasks_inferred.values.count // 0' "$summary")"
    tasks_admitted_snapshot="$(jq -r '.metrics.dispatch_tasks_admitted_snapshot.values.max // 0' "$summary")"
    tasks_started_snapshot="$(jq -r '.metrics.dispatch_tasks_started_snapshot.values.max // 0' "$summary")"
    rejected_snapshot="$(jq -r '.metrics.dispatch_rejections_snapshot.values.max // 0' "$summary")"
    active_snapshot="$(jq -r '.metrics.dispatch_active_snapshot.values.max // 0' "$summary")"
    max_active_snapshot="$(jq -r '.metrics.dispatch_max_active_snapshot.values.max // 0' "$summary")"

    cpu_avg="NA"
    rss_avg_mb="NA"
    rss_max_mb="NA"
    threads_avg="NA"
    threads_max="NA"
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

    printf '%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s\n' \
      "$target" "$vus" "$p50" "$p95" "$p99" "$total" "$throughput" "$failed" "$rejected" "$overload" \
      "$api_gate_rejected" "$host_overload" "$dispatch_tasks" "$tasks_admitted_snapshot" "$tasks_started_snapshot" "$rejected_snapshot" \
      "$active_snapshot" "$max_active_snapshot" "$errors5xx" "$cpu_avg" "$rss_avg_mb" "$rss_max_mb" "$threads_avg" "$threads_max" \
      >> "$matrix"
  done
done

echo
echo "Matrix runs completed. CSV summaries are under: $RESULT_ROOT/<endpoint>/matrix.csv"
if [[ -z "$BACKEND_PID" ]]; then
  echo "Note: process CPU/RSS/thread columns are NA; set BACKEND_PID to the backend process PID to collect them."
fi
