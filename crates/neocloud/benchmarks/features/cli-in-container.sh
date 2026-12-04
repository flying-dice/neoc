#!/usr/bin/env bash
# Use the module job's image for both cold launchers. The sample timer runs inside it.
set -euo pipefail

if (( $# == 0 )); then
    echo "Usage: $0 OPENRESTY_IMAGE --neoc-image IMAGE --runner ID --out DIR [--baseline FILE]" >&2
    exit 2
fi
resty_image=$1
shift
neoc_image=
out=
baseline=
extra=()
while (( $# )); do
    case "$1" in
        --neoc-image) neoc_image=${2:?}; shift 2 ;;
        --out) out=${2:?}; shift 2 ;;
        --baseline) baseline=${2:?}; shift 2 ;;
        *) extra+=("$1"); shift ;;
    esac
done
if [[ -z "$neoc_image" || -z "$out" ]]; then
    echo "Supply --neoc-image and --out" >&2
    exit 2
fi

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
revision=$(git -C "$here" rev-parse HEAD)
image_id=$(docker image inspect --format '{{.Id}}' "$resty_image")
mkdir -p "$out"
out=$(cd -- "$out" && pwd)
scratch=$(mktemp -d)
container=
cleanup() {
    if [[ -n "$container" ]]; then docker rm -f "$container" >/dev/null; fi
    rm -rf -- "$scratch"
}
trap cleanup EXIT
container=$(docker create "$neoc_image")
docker cp "$container:/usr/local/bin/neoc" "$scratch/neoc"
chmod a+rx "$scratch/neoc"

mounts=(
    --mount "type=bind,src=$here,dst=/feature-runner,readonly"
    --mount "type=bind,src=$scratch/neoc,dst=/feature-neoc,readonly"
    --mount "type=bind,src=$out,dst=/feature-out"
)
if [[ -n "$baseline" ]]; then
    baseline=$(cd -- "$(dirname -- "$baseline")" && pwd)/$(basename -- "$baseline")
    mounts+=(--mount "type=bind,src=$baseline,dst=/feature-baseline.json,readonly")
    extra+=(--baseline /feature-baseline.json)
fi

docker run --rm --cpus=2 --cpuset-cpus="${NEOC_BENCH_CPUSET:-0,1}" --memory=2g --memory-swap=2g \
    --network none --user "$(id -u):$(id -g)" --entrypoint /usr/bin/python3 \
    "${mounts[@]}" \
    "$resty_image" -B /feature-runner/cli_cases.py --neoc-bin /feature-neoc --out /feature-out \
    --revision "$revision" --image-id "$image_id" "${extra[@]}"
