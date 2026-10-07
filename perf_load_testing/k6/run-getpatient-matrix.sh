#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${BASE_URL:-http://127.0.0.1:8081}"
HOLD_SECONDS="${HOLD_SECONDS:-60}"
RAMP_SECONDS="${RAMP_SECONDS:-15}"
SLEEP_SECONDS="${SLEEP_SECONDS:-0.01}"
RESULT_ROOT="${RESULT_ROOT:-$(pwd)/results/getPatientList-db}"
K6_BIN="${K6_BIN:-}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
LOADS=(10 25 50 100 250 500 1000)

resolve_k6() {
  if [[ -n "$K6_BIN" && -x "$K6_BIN" ]]; then printf '%s\n' "$K6_BIN"; return; fi
  if command -v k6 >/dev/null 2>&1; then command -v k6; return; fi
  if [[ -x "$ROOT_DIR/k6" ]]; then printf '%s\n' "$ROOT_DIR/k6"; return; fi
  echo "k6 not found. Install it or set K6_BIN=/path/to/k6." >&2
  exit 2
}

require_env() {
  local name="$1"
  if [[ -z "${!name:-}" ]]; then echo "Missing required environment variable: $name" >&2; exit 2; fi
}

K6="$(resolve_k6)"
command -v jq >/dev/null 2>&1 || { echo "jq is required." >&2; exit 2; }
require_env SID_TOKEN

mkdir -p "$RESULT_ROOT"
printf 'vus,total_requests,rps,p50_ms,p95_ms,p99_ms,failed_rate,status_200,status_401,status_403,status_429,status_500,status_503,other_status\n' > "$RESULT_ROOT/matrix.csv"

for vus in "${LOADS[@]}"; do
  summary="$RESULT_ROOT/${vus}.json"
  log="$RESULT_ROOT/${vus}.log"
  echo "=== getPatientList @ ${vus} VUs ==="
  TARGET_ENDPOINT=getPatientList \
  BASE_URL="$BASE_URL" \
  VUS="$vus" \
  HOLD_SECONDS="$HOLD_SECONDS" \
  RAMP_SECONDS="$RAMP_SECONDS" \
  SLEEP_SECONDS="$SLEEP_SECONDS" \
  "$K6" run --summary-export "$summary" "$SCRIPT_DIR/getpatient-db.js" >"$log" 2>&1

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

  printf '%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s\n' \
    "$vus" "$total" "$rps" "$p50" "$p95" "$p99" "$failed" \
    "$s200" "$s401" "$s403" "$s429" "$s500" "$s503" "$other" \
    >> "$RESULT_ROOT/matrix.csv"
done

echo
echo "Completed. Results: $RESULT_ROOT/matrix.csv"
