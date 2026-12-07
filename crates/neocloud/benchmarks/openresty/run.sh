#!/usr/bin/env bash
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
revision=$(git -C "$root" rev-parse HEAD)
export BENCH_RESULTS=${BENCH_RESULTS:-$(mktemp -d "${TMPDIR:-/tmp}/neocloud-openresty-results.XXXXXX")}
mkdir -p "$BENCH_RESULTS"
BENCH_RESULTS=$(cd "$BENCH_RESULTS" && pwd)
if [ -n "$(find "$BENCH_RESULTS" -maxdepth 1 -name '*.json' -print -quit)" ]; then
    printf 'Choose a results directory without existing JSON samples: %s\n' "$BENCH_RESULTS" >&2
    exit 2
fi
export BENCH_FIXTURES
BENCH_FIXTURES=$(mktemp -d "${TMPDIR:-/tmp}/neocloud-openresty-apps.XXXXXX")
compose=(docker compose --project-name "neocloud-openresty-$$" --file "$here/compose.yaml")
diagnostics="$here/../diagnostics"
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

rounds=${BENCH_ROUNDS:-3}
duration=${BENCH_DURATION:-12}
rate=${BENCH_RATE:-400}
vus=${BENCH_VUS:-32}
rate_vus=${BENCH_RATE_VUS:-64}
workload=${BENCH_WORKLOAD:-mixed}
for value in "$rounds" "$duration" "$rate" "$vus" "$rate_vus"; do
    [[ "$value" =~ ^[1-9][0-9]*$ ]] || { echo "Round, duration, rate and VU settings must be positive integers" >&2; exit 2; }
done
case "$workload" in
    mixed|http|json|projection|postgres|redis|dynamo) ;;
    *) echo "Unknown workload $workload" >&2; exit 2 ;;
esac
case "${BENCH_MODE:-both}" in
    both) modes=(rate concurrency) ;;
    rate|concurrency) modes=("$BENCH_MODE") ;;
    *) echo "Unknown benchmark mode $BENCH_MODE" >&2; exit 2 ;;
esac

json_mode=${BENCH_NEO_JSON_MODE:-select}
case "$json_mode" in
    full|select) ;;
    *) echo "Unknown upstream JSON mode $json_mode" >&2; exit 2 ;;
esac
export BENCH_OPENRESTY_JSON_MODE=${BENCH_OPENRESTY_JSON_MODE:-select}
case "$BENCH_OPENRESTY_JSON_MODE" in
    full|select) ;;
    *) echo "Unknown OpenResty upstream JSON mode $BENCH_OPENRESTY_JSON_MODE" >&2; exit 2 ;;
esac
python3 - "$BENCH_FIXTURES/upstream.json" <<'PY'
import json
import sys

records = [
    {"id": i, "active": i % 4 != 0, "name": f"customer-{i:05d}",
     "scores": [i % 100, i % 17, i % 13],
     "attributes": {"region": "eu-west", "note": "synthetic customer analytics record"}}
    for i in range(4096)
]
with open(sys.argv[1], "w") as output:
    json.dump({"id": "bench-42", "records": records, "state": "ready"}, output, separators=(",", ":"))
PY
http_concurrency=${BENCH_HTTP_CONCURRENCY:-1}
if ! [[ "$http_concurrency" =~ ^([1-9]|[12][0-9]|3[0-2])$ ]]; then
    echo "BENCH_HTTP_CONCURRENCY must be between 1 and 32" >&2
    exit 2
fi
for app in http postgres redis dynamo; do
    folder="$BENCH_FIXTURES/bench-$app"
    mkdir "$folder"
    cp "$here/neocloud/$app.luau" "$folder/main.luau"
    permissions='"neocloud:http"'
    case "$app" in
        http) permissions+=',"@neoc/http","neocloud:env"' ;;
        postgres) permissions+=',"neocloud:sql"' ;;
        redis) permissions+=',"neocloud:cache"' ;;
        dynamo) permissions+=',"@neoc/http","@neoc/chrono","@neoc/hash","@neoc/hmac","@neoc/hex"' ;;
    esac
    printf '{"app":"bench-%s","http_concurrency":%s,"apis":[%s],"vars":{"UPSTREAM_JSON_MODE":"%s"}}\n' \
        "$app" "$http_concurrency" "$permissions" "$json_mode" > "$folder/neocloud.json"
done
read -r aws_revision aws_sha < "$here/aws-module.lock"
curl --fail --silent --show-error --location \
    "https://raw.githubusercontent.com/flying-dice/neoc-vnd-aws/$aws_revision/aws.luau" \
    -o "$BENCH_FIXTURES/bench-dynamo/aws.luau"
printf '%s  %s\n' "$aws_sha" "$BENCH_FIXTURES/bench-dynamo/aws.luau" | shasum -a 256 --check
# The NeoCloud image runs as UID 10001, separate from the host that creates these synthetic fixtures.
chmod -R a+rX "$BENCH_FIXTURES"

if [ "${BENCH_SKIP_BUILD:-0}" != 1 ]; then
    docker build --build-arg REVISION="$revision" -t "${BENCH_NEO_IMAGE:-neocloud:openresty-bench}" \
        -f "$root/crates/neocloud/Dockerfile" "$root"
fi
if [ "${BENCH_SKIP_OPENRESTY_BUILD:-0}" != 1 ]; then
    "${compose[@]}" build openresty
fi
"${compose[@]}" up -d --wait postgres redis localstack upstream
"${compose[@]}" exec -T redis valkey-cli SET nc:bench-redis:item ready
"${compose[@]}" exec -T localstack awslocal dynamodb create-table \
    --table-name bench --attribute-definitions AttributeName=id,AttributeType=S \
    --key-schema AttributeName=id,KeyType=HASH --billing-mode PAY_PER_REQUEST >/dev/null
"${compose[@]}" exec -T localstack awslocal dynamodb wait table-exists --table-name bench
"${compose[@]}" exec -T localstack awslocal dynamodb put-item --table-name bench \
    --item '{"id":{"S":"one"},"value":{"S":"ready"}}'
"${compose[@]}" up -d --wait neocloud openresty
for app in http postgres redis dynamo; do
    "${compose[@]}" exec -T neocloud neocloud deploy "/bench-apps/bench-$app" \
        --grant-declared --url http://127.0.0.1:8080 --token bench-local-only
done
"${compose[@]}" exec -T neocloud curl -fsS http://127.0.0.1:8080/apps/bench-postgres/seed
printf '\n'

{
    date -u +'%Y-%m-%dT%H:%M:%SZ'
    printf 'NeoCloud HTTP concurrency per VM=%s\n' "$http_concurrency"
    printf 'source revision %s\n' "$revision"
    git -C "$root" status --short
    docker info --format 'docker {{.Architecture}} {{.NCPU}} vCPUs {{.MemTotal}} bytes {{.KernelVersion}}'
    printf 'cpuset worker=%s load=%s postgres=%s redis=%s localstack=%s upstream=%s\n' \
        "${BENCH_RUNTIME_CPUS:-0,6}" "${BENCH_LOAD_CPUS:-1-2}" "${BENCH_POSTGRES_CPU:-3}" "${BENCH_REDIS_CPU:-4}" "${BENCH_LOCALSTACK_CPU:-5}" "${BENCH_UPSTREAM_CPU:-7}"
    printf 'AWS client %s\n' "$aws_revision"
    printf 'dynamo settings neo_vm_pool=%s openresty_keepalive_ms=%s localstack_cpus=%s\n' \
        "${BENCH_VM_POOL_SIZE:-2}" "${BENCH_OPENRESTY_DYNAMO_KEEPALIVE_MS:-60000}" "${BENCH_LOCALSTACK_CPUS:-1}"
    printf '2 vCPUs, 2 GiB per worker. %s-byte upstream body, NeoCloud JSON mode %s, OpenResty JSON mode %s\n' \
        "$(wc -c < "$BENCH_FIXTURES/upstream.json" | tr -d ' ')" "$json_mode" "$BENCH_OPENRESTY_JSON_MODE"
    worker_budget="NanoCPUs=2000000000 MemoryBytes=2147483648 Cpuset=${BENCH_RUNTIME_CPUS:-0,6}"
    for service in neocloud openresty postgres redis localstack upstream; do
        budget=$(docker inspect --format 'NanoCPUs={{.HostConfig.NanoCpus}} MemoryBytes={{.HostConfig.Memory}} Cpuset={{.HostConfig.CpusetCpus}}' \
            "$("${compose[@]}" ps -q "$service")")
        printf '%s %s\n' "$service" "$budget"
        if [[ "$service" == neocloud || "$service" == openresty ]] && [[ "$budget" != "$worker_budget" ]]; then
            printf '%s has unexpected CPU or memory limits. Expected %s; got %s.\n' "$service" "$worker_budget" "$budget" >&2
            exit 1
        fi
    done
    printf 'load CPU quota=%s memory=512 MiB cpuset=%s\n' "${BENCH_LOAD_CPU_QUOTA:-2}" "${BENCH_LOAD_CPUS:-1-2}"
    "${compose[@]}" config --images
    printf 'OpenResty image ID %s\n' "$(docker image inspect --format '{{.Id}}' neocloud-openresty:bench)"
    printf 'NeoCloud image source revision %s\n' "$(docker image inspect --format '{{index .Config.Labels "org.opencontainers.image.revision"}}' "${BENCH_NEO_IMAGE:-neocloud:openresty-bench}")"
    docker inspect --type image --format '{{.Id}} {{json .Config.Labels}}' "${BENCH_NEO_IMAGE:-neocloud:openresty-bench}" neocloud-openresty:bench
    "${compose[@]}" exec -T neocloud sh -c 'if [ -n "$NEOCLOUD_TRACE_ENDPOINT" ]; then echo "NeoCloud request tracing enabled"; else echo "NeoCloud request tracing disabled"; fi'
    "${compose[@]}" exec -T neocloud neocloud --version
    "${compose[@]}" exec -T openresty openresty -v 2>&1
    "${compose[@]}" exec -T openresty openresty -T 2>&1 |
        awk '/^[[:space:]]*multi_accept[[:space:]]+on;/ { print "OpenResty listener " $1, $2; enabled=1 }
             /^[[:space:]]*worker_processes[[:space:]]+2;/ { print "OpenResty " $1, $2; workers=1 }
             END { exit !(enabled && workers) }'
    "${compose[@]}" exec -T openresty luarocks list --porcelain
} > "$BENCH_RESULTS/provenance.txt"

measure() {
    local other=neocloud status=0
    if [ "$1" = neocloud ]; then other=openresty; fi
    if [ -n "${NEOC_DIAGNOSTIC_SERVICE:-}" ]; then
        NEOC_MEASURED_RUNTIME="$1" "$diagnostics/snapshot.sh" "$BENCH_RESULTS/$1-$2-$3.before.cgroup" "${compose[@]}"
    fi
    "${compose[@]}" pause "$other"
    "${compose[@]}" run --rm --no-deps -T --user "$(id -u):$(id -g)" \
        -e "RUNTIME=$1" -e "MODE=$2" -e "WORKLOAD=$workload" -e "DURATION=$duration" \
        -e "NEO_JSON_MODE=$json_mode" -e "OPENRESTY_JSON_MODE=$BENCH_OPENRESTY_JSON_MODE" \
        -e "HTTP_CONCURRENCY=$http_concurrency" -e "RATE=$rate" -e "VUS=$vus" -e "RATE_VUS=$rate_vus" -e "FILE=$1-$2-$3.json" \
        load run --quiet /work/load.js || status=$?
    if [ -n "${NEOC_DIAGNOSTIC_SERVICE:-}" ]; then
        NEOC_MEASURED_RUNTIME="$1" "$diagnostics/snapshot.sh" "$BENCH_RESULTS/$1-$2-$3.after.cgroup" "${compose[@]}"
    fi
    "${compose[@]}" unpause "$other"
    # k6 writes the trial before returning 99 for its invalid-response threshold.
    # The final report fails on those counts after both runtimes complete their trials.
    if [ "$status" = 99 ]; then return 0; fi
    return "$status"
}

for ((round = 1; round <= rounds; round++)); do
    for mode in "${modes[@]}"; do
        if (( round % 2 )); then
            measure neocloud "$mode" "$round"
            measure openresty "$mode" "$round"
        else
            measure openresty "$mode" "$round"
            measure neocloud "$mode" "$round"
        fi
    done
done
report_args=(--expected-rounds "$rounds")
for mode in "${modes[@]}"; do report_args+=(--expected-mode "$mode"); done
python3 "$here/report.py" "$BENCH_RESULTS" "${report_args[@]}" "$@" 2>&1 | tee "$BENCH_RESULTS/report.txt"
