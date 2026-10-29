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

OS_NAME="$(uname -s)"
CPU_TICKS_PER_SECOND="$(getconf CLK_TCK 2>/dev/null || printf '100')"
printf 'timestamp,pid,cpu_pct,rss_kb,threads\n' > "$OUTPUT"

cpu_time_seconds_from_ps() {
  local raw="$1"
  awk -v value="$raw" 'BEGIN {
    days = 0
    if (index(value, "-") > 0) {
      split(value, parts, "-")
      days = parts[1] + 0
      value = parts[2]
    }
    count = split(value, parts, ":")
    if (count == 3) seconds = days * 86400 + parts[1] * 3600 + parts[2] * 60 + parts[3]
    else if (count == 2) seconds = days * 86400 + parts[1] * 60 + parts[2]
    else seconds = days * 86400 + value
    printf "%.6f\n", seconds
  }'
}

read_process_metrics() {
  local cpu_time rss threads raw_cpu_time rest cpu_ticks
  case "$OS_NAME" in
    Linux)
      # /proc reports cumulative process CPU in clock ticks; delta / elapsed time gives
      # stage-local CPU utilization and avoids ps's since-start average.
      [[ -r "/proc/$PID/stat" ]] || return 1
      rest="$(cat "/proc/$PID/stat")"
      rest="${rest##*) }" # strip PID and the possibly space-containing command name
      cpu_ticks="$(awk '{ printf "%.0f", $12 + $13 }' <<< "$rest")"
      cpu_time="$(awk -v ticks="$cpu_ticks" -v hz="$CPU_TICKS_PER_SECOND" 'BEGIN { printf "%.6f", ticks / hz }')"
      read -r rss threads < <(ps -p "$PID" -o rss= -o nlwp= | awk 'NF >= 2 { print $1, $2; found=1 } END { if (!found) exit 1 }') || return 1
      ;;
    Darwin)
      # macOS ps exposes CPU time but its %CPU is a decaying average; use CPU-time
      # deltas for each sampling interval instead. -M emits one row per thread.
      raw_cpu_time="$(ps -p "$PID" -o time= | awk 'NF { print $1; found=1 } END { if (!found) exit 1 }')" || return 1
      cpu_time="$(cpu_time_seconds_from_ps "$raw_cpu_time")"
      read -r rss < <(ps -p "$PID" -o rss= | awk 'NF { print $1; found=1 } END { if (!found) exit 1 }') || return 1
      threads="$(ps -M -p "$PID" 2>/dev/null | awk 'NR > 1 { count++ } END { print count+0 }')"
      ;;
    *)
      # Best-effort fallback for Unix variants exposing ps time and nlwp.
      raw_cpu_time="$(ps -p "$PID" -o time= | awk 'NF { print $1; found=1 } END { if (!found) exit 1 }')" || return 1
      cpu_time="$(cpu_time_seconds_from_ps "$raw_cpu_time")"
      read -r rss threads < <(ps -p "$PID" -o rss= -o nlwp= 2>/dev/null | awk 'NF >= 2 { print $1, $2; found=1 } END { if (!found) exit 1 }') || return 1
      ;;
  esac
  printf '%s %s %s\n' "$cpu_time" "$rss" "$threads"
}

end=$((SECONDS + DURATION_SECONDS))
previous_cpu_time=""
previous_sample_seconds=""
while (( SECONDS < end )); do
  now="$(date '+%Y-%m-%dT%H:%M:%S%z')"
  if metrics="$(read_process_metrics)"; then
    read -r current_cpu_time rss threads <<< "$metrics"
    sample_seconds="$SECONDS"
    cpu_pct=""
    if [[ -n "$previous_cpu_time" && -n "$previous_sample_seconds" ]]; then
      elapsed_seconds=$((sample_seconds - previous_sample_seconds))
      if (( elapsed_seconds > 0 )); then
        cpu_pct="$(awk -v current="$current_cpu_time" -v previous="$previous_cpu_time" -v elapsed="$elapsed_seconds" 'BEGIN { delta=current-previous; if (delta < 0) delta=0; printf "%.2f", 100*delta/elapsed }')"
      fi
    fi
    printf '%s,%s,%s,%s,%s\n' "$now" "$PID" "$cpu_pct" "$rss" "$threads" >> "$OUTPUT"
    previous_cpu_time="$current_cpu_time"
    previous_sample_seconds="$sample_seconds"
  else
    # Preserve an explicit empty sample if the process exits during a stage.
    printf '%s,%s,,,,\n' "$now" "$PID" >> "$OUTPUT"
    break
  fi
  sleep "$INTERVAL_SECONDS"
done

echo "Wrote $OUTPUT"
