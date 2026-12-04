#!/usr/bin/env bash
set -euo pipefail

if (( $# < 2 )); then
    echo "Usage: $0 OPENRESTY_IMAGE [paired.py run arguments]" >&2
    exit 2
fi
export NEOC_BENCH_RESTY_IMAGE=$1
shift
bench_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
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
postgres=$(address postgres)
mysql=$(address mysql)
python3 "$bench_dir/paired.py" run --resty-image "$NEOC_BENCH_RESTY_IMAGE" \
    --network "${project}_default" \
    --env "NEOC_BENCH_UPSTREAM=$upstream:8080" \
    --env "NEOC_BENCH_POSTGRES_URL=postgres://bench:bench@$postgres:5432/bench" \
    --env "NEOC_BENCH_MYSQL_URL=mysql://bench:bench@$mysql:3306/bench" "$@"
