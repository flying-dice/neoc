#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mode=${1:-}
case "$mode" in
    mixed) command=("$here/../openresty/run.sh") ;;
    cpu|io) export NEIGHBOR_NOISE_OPERATION=$mode; command=("$here/../openresty/neighbors/measure.sh") ;;
    cli)
        shift
        if [ "$#" -eq 0 ]; then echo "Usage: capture.sh cli <neoc executable> [args...]" >&2; exit 2; fi
        command=("$@")
        ;;
    *) echo "Usage: capture.sh mixed|cpu|io or capture.sh cli <neoc executable> [args...]" >&2; exit 2 ;;
esac
export NEOC_DIAGNOSTIC_SERVICE
NEOC_DIAGNOSTIC_SERVICE="neoc-$mode-$(date -u +%Y%m%dT%H%M%SZ)-$$"
export BENCH_RESULTS=${BENCH_RESULTS:-${XDG_STATE_HOME:-$HOME/.local/state}/neoc/diagnostics/$NEOC_DIAGNOSTIC_SERVICE}
mkdir -p "$BENCH_RESULTS"
if [ -n "$(ls -A "$BENCH_RESULTS")" ]; then echo "Use an empty capture directory" >&2; exit 2; fi
docker compose -f "$here/compose.yaml" up -d
curl --retry 12 --retry-delay 1 --retry-all-errors --fail --silent http://127.0.0.1:16686/api/v3/services >/dev/null
start=$(date -u +%Y-%m-%dT%H:%M:%SZ)
status=0
exit_field=benchmark_exit
if [ "$mode" = cli ]; then
    exit_field=command_exit
    export OTEL_SERVICE_NAME="$NEOC_DIAGNOSTIC_SERVICE"
    export NEOC_TRACE_ENDPOINT=http://127.0.0.1:4318/v1/traces
fi
"${command[@]}" || status=$?
# Give the collector's six-second tail decision and batch export time to finish.
sleep 8
printf 'service=%s\nstart=%s\n%s=%s\n' "$NEOC_DIAGNOSTIC_SERVICE" "$start" "$exit_field" "$status" > "$BENCH_RESULTS/capture.txt"
report_status=0
"$(git -C "$here" rev-parse --show-toplevel)/scripts/lute.sh" run "$here/report.luau" "$BENCH_RESULTS" "$NEOC_DIAGNOSTIC_SERVICE" "$start" || report_status=$?
if [ "$status" -eq 0 ]; then status=$report_status; fi
printf 'Diagnostic capture: %s\n' "$BENCH_RESULTS"
exit "$status"
