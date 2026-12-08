#!/usr/bin/env bash
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
base=$(dirname "$here")
root=$(git -C "$here" rev-parse --show-toplevel)

rate=${NEIGHBOR_RATE:-1200}
seconds=${NEIGHBOR_DURATION:-12}
rounds=${NEIGHBOR_ROUNDS:-3}
noise_vus=${NEIGHBOR_NOISE_VUS:-8}
foreground_vus=${NEIGHBOR_FOREGROUND_VUS:-256}
noise_operation=${NEIGHBOR_NOISE_OPERATION:-cpu}
export NEIGHBOR_OPENRESTY_TOPOLOGY=${NEIGHBOR_OPENRESTY_TOPOLOGY:-isolated}
case "$NEIGHBOR_OPENRESTY_TOPOLOGY" in
    isolated|shared) ;;
    *) echo "NEIGHBOR_OPENRESTY_TOPOLOGY must be isolated or shared" >&2; exit 2 ;;
esac
case "$noise_operation" in
    cpu|io) ;;
    *) echo "NEIGHBOR_NOISE_OPERATION must be cpu or io" >&2; exit 2 ;;
esac
for value in "$rate" "$seconds" "$rounds" "$noise_vus" "$foreground_vus"; do
    [[ "$value" =~ ^[1-9][0-9]*$ ]] || { echo "Benchmark settings must be positive integers" >&2; exit 2; }
done

export BENCH_RESULTS=${BENCH_RESULTS:-$(mktemp -d "${TMPDIR:-/tmp}/neocloud-neighbors-results.XXXXXX")}
mkdir -p "$BENCH_RESULTS"
BENCH_RESULTS=$(cd "$BENCH_RESULTS" && pwd)
if [ -n "$(find "$BENCH_RESULTS" -maxdepth 1 -name '*.json' -print -quit)" ]; then
    printf 'Choose a results directory without existing JSON samples: %s\n' "$BENCH_RESULTS" >&2
    exit 2
fi
export BENCH_FIXTURES
BENCH_FIXTURES=$(mktemp -d "${TMPDIR:-/tmp}/neocloud-neighbors-apps.XXXXXX")
export BENCH_NEO_IMAGE=${BENCH_NEO_IMAGE:-neocloud:neighbors-bench}
compose=(docker compose --project-name "neocloud-neighbors-$$" -f "$base/compose.yaml" -f "$here/compose.yaml")
diagnostics="$base/../diagnostics"
if [ -n "${NEOC_DIAGNOSTIC_SERVICE:-}" ]; then
    compose+=(-f "$diagnostics/bench.compose.yaml")
fi

cleanup() {
    status=$?
    if [ "$status" -ne 0 ]; then
        "${compose[@]}" logs --no-color > "$BENCH_RESULTS/containers.log" 2>&1 || true
        "${compose[@]}" unpause neocloud openresty >/dev/null 2>&1 || true
    fi
    "${compose[@]}" down --volumes --remove-orphans >/dev/null 2>&1 || true
    rm -r "$BENCH_FIXTURES"
    printf 'Benchmark results in %s\n' "$BENCH_RESULTS"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

apps=()
http_concurrency=${BENCH_HTTP_CONCURRENCY:-1}
if ! [[ "$http_concurrency" =~ ^([1-9]|[12][0-9]|3[0-2])$ ]]; then
    echo "BENCH_HTTP_CONCURRENCY must be between 1 and 32" >&2
    exit 2
fi
for number in {1..10}; do
    app=$(printf 'tenant%02d' "$number")
    apps+=("$app")
    folder="$BENCH_FIXTURES/$app"
    mkdir "$folder"
    cp "$here/neocloud.luau" "$folder/main.luau"
    permissions='"neocloud:http","neocloud:node","neocloud:cache"'
    if [ "$number" = 10 ]; then permissions+=',"@neoc/hash","@neoc/base64","@neoc/http"'; fi
    printf '{"app":"%s","http_concurrency":%s,"apis":[%s]}\n' "$app" "$http_concurrency" "$permissions" > "$folder/neocloud.json"
done
# The NeoCloud service UID must be able to read these synthetic fixtures.
chmod -R a+rX "$BENCH_FIXTURES"
if [ "${BENCH_SKIP_BUILD:-0}" != 1 ]; then
    docker build --build-arg REVISION="$(git -C "$root" rev-parse HEAD)" -t "$BENCH_NEO_IMAGE" \
        -f "$root/crates/neocloud/Dockerfile" "$root"
fi
"${compose[@]}" build openresty
"${compose[@]}" up -d --wait postgres redis neocloud openresty
if [ "$noise_operation" = io ]; then
    "${compose[@]}" up -d --wait io-upstream
fi
for app in "${apps[@]}"; do
    "${compose[@]}" exec -T redis valkey-cli SET "nc:$app:item" ready >/dev/null
    "${compose[@]}" exec -T neocloud neocloud deploy "/bench-apps/$app" \
        --grant-declared --url http://127.0.0.1:8080 --token bench-local-only
done

{
    date -u +'%Y-%m-%dT%H:%M:%SZ'
    if [ -n "${GITHUB_RUN_ID:-}" ]; then
        printf '%s/%s/actions/runs/%s attempt %s (%s)\n' \
            "$GITHUB_SERVER_URL" "$GITHUB_REPOSITORY" "$GITHUB_RUN_ID" "$GITHUB_RUN_ATTEMPT" "${MODE:-local}"
    fi
    printf 'NeoCloud HTTP concurrency per VM=%s\n' "$http_concurrency"
    printf 'source revision %s\n' "$(git -C "$root" rev-parse HEAD)"
    docker info --format 'docker {{.Architecture}} {{.NCPU}} vCPUs {{.MemTotal}} bytes {{.KernelVersion}}'
    printf 'NeoCloud VMs per app=%s, 2 Tokio threads\n' "${BENCH_VM_POOL_SIZE:-2}"
    printf 'OpenResty topology=%s\n' "$NEIGHBOR_OPENRESTY_TOPOLOGY"
    services=(neocloud openresty postgres redis)
    if [ "$noise_operation" = io ]; then services+=(io-upstream); fi
    printf 'load CPU quota=%s cpuset=%s\n' "${BENCH_LOAD_CPU_QUOTA:-2}" "${BENCH_LOAD_CPUS:-1-2}"
    for runtime in "${services[@]}"; do
        printf '%s ' "$runtime"
        docker inspect --format '{{.Image}} NanoCPUs={{.HostConfig.NanoCpus}} MemoryBytes={{.HostConfig.Memory}} Cpuset={{.HostConfig.CpusetCpus}}' \
            "$("${compose[@]}" ps -q "$runtime")"
    done
    "${compose[@]}" exec -T neocloud neocloud --version
    "${compose[@]}" exec -T openresty openresty -v 2>&1
    "${compose[@]}" exec -T openresty luarocks list --porcelain
    openresty_config=(-c /usr/local/openresty/nginx/conf/nginx.conf)
    if [ "$NEIGHBOR_OPENRESTY_TOPOLOGY" = isolated ]; then
        openresty_config=(-p /tmp/neoc-neighbors-gateway/ -c nginx.conf)
        "${compose[@]}" top openresty
    fi
    "${compose[@]}" exec -T openresty openresty -T "${openresty_config[@]}" 2>&1 |
        awk '/^[[:space:]]*multi_accept / { print "OpenResty listener " $1, $2 }'
} > "$BENCH_RESULTS/provenance.txt"

measure() {
    local runtime="$1" profile="$2" round="$3" other=neocloud status=0
    if [ "$runtime" = neocloud ]; then other=openresty; fi
    if [ -n "${NEOC_DIAGNOSTIC_SERVICE:-}" ]; then
        NEOC_MEASURED_RUNTIME="$1" "$diagnostics/snapshot.sh" "$BENCH_RESULTS/$1-$2-$3.before.cgroup" "${compose[@]}"
    fi
    "${compose[@]}" pause "$other"
    "${compose[@]}" run --rm --no-deps -T --user "$(id -u):$(id -g)" \
        -e "RUNTIME=$runtime" -e "PROFILE=$profile" -e "RATE=$rate" -e "DURATION=$seconds" \
        -e "SEED=$((47000 + round))" -e "NOISE_VUS=$noise_vus" -e "FOREGROUND_VUS=$foreground_vus" \
        -e "NOISE_OPERATION=$noise_operation" -e "OPENRESTY_TOPOLOGY=$NEIGHBOR_OPENRESTY_TOPOLOGY" \
        -e "FILE=$runtime-$profile-$round.json" load run --quiet /work/load.js || status=$?
    if [ -n "${NEOC_DIAGNOSTIC_SERVICE:-}" ]; then
        NEOC_MEASURED_RUNTIME="$1" "$diagnostics/snapshot.sh" "$BENCH_RESULTS/$1-$2-$3.after.cgroup" "${compose[@]}"
    fi
    "${compose[@]}" unpause "$other"
    return "$status"
}

for ((round = 1; round <= rounds; round++)); do
    if (( round % 2 )); then
        measure neocloud clean "$round"
        measure openresty clean "$round"
        measure openresty noisy "$round"
        measure neocloud noisy "$round"
    else
        measure openresty noisy "$round"
        measure neocloud noisy "$round"
        measure neocloud clean "$round"
        measure openresty clean "$round"
    fi
done
"$root/scripts/lute.sh" run "$here/report.luau" "$BENCH_RESULTS" | tee "$BENCH_RESULTS/report.md"
