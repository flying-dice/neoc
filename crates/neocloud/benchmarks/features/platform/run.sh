#!/usr/bin/env bash
set -euo pipefail

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
export FEATURE_SAMPLES=${FEATURE_SAMPLES:?Choose a fresh output directory}
mkdir -p "$FEATURE_SAMPLES"
FEATURE_SAMPLES=$(cd -- "$FEATURE_SAMPLES" && pwd)
if [[ -n "$(find "$FEATURE_SAMPLES" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
    echo "Use an empty output directory: $FEATURE_SAMPLES" >&2
    exit 2
fi
export FEATURE_QUEUE=0 FEATURE_CRON=0
selection=0
arguments=()
baseline=
while (( $# )); do
    case "$1" in
        --case)
            selection=1
            case "${2:?}" in
                queue) FEATURE_QUEUE=1 ;;
                cron) FEATURE_CRON=1 ;;
            esac
            arguments+=("$1" "$2")
            shift 2
            ;;
        --baseline)
            baseline=$(cd -- "$(dirname -- "${2:?}")" && pwd)/$(basename -- "$2")
            arguments+=(--baseline /out/reference.json)
            shift 2
            ;;
        *) arguments+=("$1"); shift ;;
    esac
done
if [[ $selection == 0 ]]; then
    FEATURE_QUEUE=1 FEATURE_CRON=1
fi
compose=(docker compose --project-name "feature-perf-$$" --file "$here/compose.yaml")
fixtures=$(mktemp -d "${TMPDIR:-/tmp}/neocloud-platform-fixtures.XXXXXX")
export FEATURE_PGMQ_SQL="$fixtures/pgmq.sql"

cleanup() {
    local code=$?
    if (( code )); then
        "${compose[@]}" logs --no-color > "$FEATURE_SAMPLES/containers.log" 2>&1 || true
    fi
    "${compose[@]}" down --volumes --remove-orphans >/dev/null 2>&1 || true
    rm -rf -- "$fixtures"
}
trap cleanup EXIT

read -r pgmq_version pgmq_revision pgmq_sha < "$here/pgmq.lock"
curl --fail --silent --show-error --location \
    "https://raw.githubusercontent.com/pgmq/pgmq/$pgmq_revision/pgmq-extension/sql/pgmq.sql" \
    -o "$FEATURE_PGMQ_SQL"
printf '%s  %s\n' "$pgmq_sha" "$FEATURE_PGMQ_SQL" | shasum -a 256 --check
chmod a+rX "$fixtures" "$FEATURE_PGMQ_SQL"
trap 'exit 130' INT
trap 'exit 143' TERM

if [[ -n "$baseline" ]]; then
    cp -- "$baseline" "$FEATURE_SAMPLES/reference.json"
fi
revision=$(git -C "$root" rev-parse HEAD)
arguments+=(--revision "$revision" --runtime-cpus "${FEATURE_RUNTIME_CPUS:-0,1}"
            --postgres-cpu "${FEATURE_POSTGRES_CPU:-2}")
"${compose[@]}" up -d --wait --wait-timeout 90 postgres neocloud openresty
"${compose[@]}" exec -T neocloud neocloud deploy /feature-app --grant-declared \
    --url http://127.0.0.1:8080 --token feature-local
{
    printf '%s\n' "$revision"
    printf 'PGMQ %s %s sha256:%s\n' "$pgmq_version" "$pgmq_revision" "$pgmq_sha"
    git -C "$root" status --short
    printf 'Arguments:'
    printf ' %q' "${arguments[@]}"
    printf '\n'
    docker info --format 'Docker {{.Architecture}} {{.NCPU}} CPUs {{.MemTotal}} bytes {{.KernelVersion}}'
    for service in neocloud openresty postgres; do
        printf '%s ' "$service"
        docker inspect --format '{{.Image}} NanoCPUs={{.HostConfig.NanoCpus}} Memory={{.HostConfig.Memory}} CPUset={{.HostConfig.CpusetCpus}}' \
            "$("${compose[@]}" ps -q "$service")"
    done
    "${compose[@]}" exec -T neocloud neocloud --version
    "${compose[@]}" exec -T openresty openresty -v 2>&1
    "${compose[@]}" exec -T openresty luarocks list --porcelain
} > "$FEATURE_SAMPLES/provenance.txt"
"${compose[@]}" run --rm --no-deps -T --user "$(id -u):$(id -g)" measure "${arguments[@]}"
