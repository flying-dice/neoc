#!/usr/bin/env bash
# Run the paired neoc-vs-Lute workloads locally in Docker:
#
#   crates/neoc/benchmarks/lute/bench.sh [OUT.json] [paired.luau run options, e.g. --pairs 5 --case startup-empty]
#
# Builds the bench image (Lute v1.0.0 built Release from its tag + the pinned Rust toolchain), builds neoc from this checkout in a
# container of it (cargo's target and home in named volumes, not on the host disk), then runs paired.luau (on the image's release Lute) in another
# container of the same image, pinned to two CPUs with 2 GiB, fixtures on a tmpfs. Containers are removed as they
# exit and the volumes at the end (NEOC_LUTE_BENCH_KEEP_VOLUMES=1 keeps them for another run); the image stays.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
out=${1:-$here/results/local-$(date -u +%Y%m%dT%H%M%SZ).json}
[[ $# -gt 0 ]] && shift
mkdir -p "$(dirname "$out")"
out_dir=$(cd "$(dirname "$out")" && pwd)

image=neoc-lute-bench:local
target=neoc-lute-bench-target
cargo_home=neoc-lute-bench-cargo
cpus=${NEOC_LUTE_BENCH_CPUS:-0,1}
rev=$(git -C "$repo" rev-parse HEAD)
# dirty when any input of the neoc build differs from HEAD: the workspace's manifests and toolchain, and every crate
# (neoc links the core, the std and lib modules, Lute's library and its native modules), untracked files included; the
# benchmark folders, which this run writes its report to, are not build inputs
dirty=$(git -C "$repo" status --porcelain -- Cargo.toml Cargo.lock rust-toolchain.toml .cargo crates \
    ':(exclude)crates/*/benchmarks/*' | head -c1)
[[ -n $dirty ]] && rev="$rev-dirty"
variant=$(grep -E '^mlua +=' "$repo/Cargo.toml" | sed -E 's/.*features *= *\[([^]]*)\].*/\1/' | tr -d ' "')

cleanup() {
    if [[ ${NEOC_LUTE_BENCH_KEEP_VOLUMES:-0} != 1 ]]; then
        docker volume rm -f "$target" "$cargo_home" >/dev/null
    fi
}
trap cleanup EXIT

docker build --quiet --tag "$image" "$here" >/dev/null
lute_commit=$(sed -nE 's/^ARG LUTE_COMMIT=([0-9a-f]+)$/\1/p' "$here/Dockerfile")
lute_builder=$(sed -nE 's/^FROM (ubuntu:[^ ]*) AS lute-release$/\1/p' "$here/Dockerfile")
lute_image="lute $lute_commit built Release with clang in $lute_builder (Dockerfile stage lute-release)"
rust_image=$(sed -nE 's/^FROM (rust:[^ ]*)$/\1/p' "$here/Dockerfile")

echo "building neoc $rev (mlua features: $variant)" >&2
docker run --rm \
    --volume "$repo:/src:ro" --volume "$target:/target" --volume "$cargo_home:/cargo-home" \
    --env CARGO_TARGET_DIR=/target --env CARGO_HOME=/cargo-home --env NEOC_GIT_REV="$rev" \
    --workdir /src "$image" \
    cargo build --release --locked -p neoc

echo "running paired trials on CPUs $cpus" >&2
docker run --rm \
    --cpuset-cpus "$cpus" --memory 2g --tmpfs /work:exec,size=512m \
    --volume "$target:/target:ro" --volume "$here/..:/benchmarks:ro" --volume "$out_dir:/out" \
    --env NEOC_GIT_REV="$rev" --env NEOC_LUTE_BENCH_VARIANT="mlua features: $variant" \
    --env NEOC_LUTE_BENCH_LUTE_IMAGE="$lute_image" --env NEOC_LUTE_BENCH_RUST_IMAGE="$rust_image" \
    --env NEOC_LUTE_BENCH_PROFILE="local-docker-cpuset-$cpus" \
    "$image" \
    lute run /benchmarks/lute/paired.luau run --neoc /target/release/neoc --lute /usr/local/bin/lute \
    --out "/out/$(basename "$out")" --scratch /work "$@"
