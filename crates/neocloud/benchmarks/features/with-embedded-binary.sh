#!/usr/bin/env bash
# Extract the image's exact release binary for the local Linux acceptance lane.
set -euo pipefail

if (( $# < 2 )); then
    echo "Usage: $0 NEOCLOUD_IMAGE COMMAND [ARGUMENT ...]" >&2
    exit 2
fi
if [[ "$(uname -s)" != Linux || "$(id -u)" = 0 ]]; then
    echo "The embedded lane needs a non-root Linux user so PostgreSQL can initialize its data directory" >&2
    exit 2
fi
image=$1
shift
scratch=$(mktemp -d)
container=
cleanup() {
    if [[ -n "$container" ]]; then docker rm -fv "$container" >/dev/null 2>&1 || true; fi
    rm -rf -- "$scratch"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

export NEOCLOUD_EMBEDDED_IMAGE_ID
NEOCLOUD_EMBEDDED_IMAGE_ID=$(docker image inspect --format '{{.Id}}' "$image")
container=$(docker create "$image")
docker cp "$container:/usr/local/bin/neocloud" "$scratch/neocloud"
mkdir -m 700 "$scratch/home"
export HOME="$scratch/home"
export NEOCLOUD_BIN="$scratch/neocloud"
export NEOCLOUD_SPEC_COLD_EMBEDDED=1
export NEOCLOUD_EMBEDDED_BINARY_SHA256
NEOCLOUD_EMBEDDED_BINARY_SHA256=$(sha256sum "$NEOCLOUD_BIN" | cut -d ' ' -f 1)
"$NEOCLOUD_BIN" --version
"$@"
