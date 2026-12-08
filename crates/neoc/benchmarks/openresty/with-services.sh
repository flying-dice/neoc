#!/usr/bin/env bash
set -euo pipefail

if (( $# < 2 )); then
    echo "Usage: $0 OPENRESTY_IMAGE [paired.luau run arguments]" >&2
    exit 2
fi
export NEOC_BENCH_RESTY_IMAGE=$1
shift
bench_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$bench_dir/../../../.." && pwd)
project="neocbench-$$"
compose=(docker compose --project-name "$project" --file "$bench_dir/compose.yaml")
trap '"${compose[@]}" down --volumes --remove-orphans' EXIT
"${compose[@]}" up --wait --wait-timeout 150

address() {
    local container
    container=$("${compose[@]}" ps -q "$1")
    docker inspect --format '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$container"
}

upstream=$(address upstream)
export NEOC_BENCH_TOPOLOGY
NEOC_BENCH_TOPOLOGY=$("$root/scripts/lute.sh" run "$bench_dir/topology.luau" "$bench_dir" "$("${compose[@]}" ps -q)")
"$root/scripts/lute.sh" run "$bench_dir/paired.luau" run --resty-image "$NEOC_BENCH_RESTY_IMAGE" \
    --network "${project}_default" --env "NEOC_BENCH_UPSTREAM=$upstream:8080" "$@"
