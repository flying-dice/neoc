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
export NEOC_BENCH_TOPOLOGY
NEOC_BENCH_TOPOLOGY=$(python3 - "$bench_dir" "$("${compose[@]}" ps -q)" <<'TOPOLOGY'
import hashlib
import json
from pathlib import Path
import subprocess
import sys

root = Path(sys.argv[1])
ids = sys.argv[2].splitlines()
containers = json.loads(subprocess.check_output(["docker", "inspect", *ids]))
services = {}
for container in containers:
    config = container["Config"]
    name = config["Labels"]["com.docker.compose.service"]
    resources = container["HostConfig"]
    services[name] = {
        "image": config["Image"],
        "image_id": container["Image"],
        "cpuset": resources["CpusetCpus"],
        "nano_cpus": resources["NanoCpus"],
        "memory_bytes": resources["Memory"],
    }
files = ("compose.yaml", "upstream.py")
checksums = {f: hashlib.sha256((root / f).read_bytes()).hexdigest() for f in files}
print(json.dumps({"files": checksums, "services": services}, sort_keys=True))
TOPOLOGY
)
python3 "$bench_dir/paired.py" run --resty-image "$NEOC_BENCH_RESTY_IMAGE" \
    --network "${project}_default" --env "NEOC_BENCH_UPSTREAM=$upstream:8080" "$@"
