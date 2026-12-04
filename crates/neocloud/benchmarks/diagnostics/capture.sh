#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
case "${1:-}" in
    mixed) runner="$here/../openresty/run.sh" ;;
    cpu|io) export NEIGHBOR_NOISE_OPERATION=$1; runner="$here/../openresty/neighbors/run.sh" ;;
    *) echo "Usage: capture.sh mixed|cpu|io" >&2; exit 2 ;;
esac
export NEOC_DIAGNOSTIC_SERVICE
NEOC_DIAGNOSTIC_SERVICE="neoc-$1-$(date -u +%Y%m%dT%H%M%SZ)-$$"
export BENCH_RESULTS=${BENCH_RESULTS:-${XDG_STATE_HOME:-$HOME/.local/state}/neoc/diagnostics/$NEOC_DIAGNOSTIC_SERVICE}
mkdir -p "$BENCH_RESULTS"
if [ -n "$(ls -A "$BENCH_RESULTS")" ]; then echo "Use an empty capture directory" >&2; exit 2; fi
docker compose -f "$here/compose.yaml" up -d
curl --retry 12 --retry-delay 1 --retry-all-errors --fail --silent http://127.0.0.1:16686/api/v3/services >/dev/null
start=$(date -u +%Y-%m-%dT%H:%M:%SZ)
status=0
"$runner" || status=$?
# Give the collector's six-second tail decision and batch export time to finish.
sleep 8
printf 'service=%s\nstart=%s\nbenchmark_exit=%s\n' "$NEOC_DIAGNOSTIC_SERVICE" "$start" "$status" > "$BENCH_RESULTS/capture.txt"
report_status=0
python3 "$here/report.py" "$BENCH_RESULTS" "$NEOC_DIAGNOSTIC_SERVICE" "$start" || report_status=$?
if [ "$status" -eq 0 ]; then status=$report_status; fi
printf 'Diagnostic capture: %s\n' "$BENCH_RESULTS"
exit "$status"
