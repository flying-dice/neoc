#!/usr/bin/env bash
# Runs a command in the CI image with this checkout mounted: the one way a Linux CI job runs, locally and on GitHub
# (decision 042). The arguments are a Luau script of the checkout and its arguments, run by the pinned Lute:
#
#   tooling/ci/run.sh scripts/ci.luau --affected            # every job this branch's change selects, cheapest first
#   tooling/ci/run.sh scripts/ci.luau lint                  # one job
#   NEOC_CI_IMAGE_REF=neoc-ci:local tooling/ci/run.sh ...   # a given image (CI passes the one it built or pulled)
#
# Without NEOC_CI_IMAGE_REF it uses ghcr.io/flying-dice/neoc-ci:<the hash of tooling/ci's build context>. Either is used
# when present, else pulled, else built here from tooling/ci/Dockerfile.
#
# The checkout, the host's /tmp and a home folder for the run are mounted at their own paths, and the container uses
# the host's network, its Docker socket and the caller's user: a path or port a job hands to a container it starts with
# `docker run` or Compose means the same thing on the host, and what a job writes stays the caller's. Cargo's registry
# is the host's (`$CARGO_HOME/registry`), so CI's cache and a local cargo share it. GITHUB_TOKEN passes through, for the
# downloads that call GitHub. The checkout must hold its .git (a clone, not a linked worktree): the selector runs git.
#
# Docker Desktop (WSL, macOS) runs containers in a VM of its own, where `--network host` is not this machine's network:
# a port a container publishes on 127.0.0.1 is not listening there, and `host-gateway` is the Windows or macOS host, not
# the network the CI container is on. So there the CI container runs on a native engine of its own, a `docker:dind`
# container (neoc-ci-engine-<hash of $HOME>, with the home folder and /tmp mounted at their own paths and its images
# kept in a volume of the same name), where those mean what they mean on a GitHub runner. NEOC_CI_ENGINE=host skips it.
set -euo pipefail

case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*)
    echo "tooling/ci/run.sh needs Linux and Docker: run this in WSL or the CI image (see AGENTS.md, \"Before you push: run CI locally\")" >&2
    exit 2 ;;
esac
[ $# -gt 0 ] || { echo "usage: tooling/ci/run.sh <script.luau> [args...]" >&2; exit 2; }

repo="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo"
[ -d .git ] || { echo "tooling/ci/run.sh: $repo has no .git folder (a linked worktree?): run it from a clone" >&2; exit 2; }

# The image is amd64 only (an Apple Silicon Mac runs it emulated). One that is neither here nor published (a change to
# the image, or a fork's pull request, which cannot publish) is built here, from this checkout.
# A reference pinned to a digest (what CI's ci-image job hands out) is published by definition: it is pulled, with
# retries, and never rebuilt.
image="${NEOC_CI_IMAGE_REF:-ghcr.io/flying-dice/neoc-ci:$(scripts/lute.sh run scripts/ci.luau image-tag)}"
pull() { docker pull -q --platform linux/amd64 "$image" >/dev/null; }
if ! docker image inspect "$image" >/dev/null 2>&1; then
  case "$image" in
    *@sha256:*)
      pull || { sleep 10; pull; } || { sleep 30; pull; } || { echo "tooling/ci/run.sh: cannot pull $image" >&2; exit 1; } ;;
    *)
      if ! pull 2>/dev/null; then
        echo "tooling/ci/run.sh: $image is not published: building it here" >&2
        docker build --platform linux/amd64 -f tooling/ci/Dockerfile -t "$image" .
      fi ;;
  esac
fi

home="${NEOC_CI_HOME:-/tmp/neoc-ci-home-$(id -u)}"
registry="${CARGO_HOME:-$HOME/.cargo}"
mkdir -p "$home" "$registry/registry" "$registry/git"
socket=/var/run/docker.sock
passed=(GITHUB_TOKEN GITHUB_ACTIONS CI NEOC_CI_SELECTION NEOC_CI_RECEIPT REVISION IMAGE_VERSION RELEASE_TAG)

docker=(docker)
socket_group=
if [ "${NEOC_CI_ENGINE:-}" != host ] && [ "$(docker info --format '{{.OperatingSystem}}' 2>/dev/null)" = "Docker Desktop" ]; then
  # one engine per home folder (what it mounts): another WSL user on the same Docker Desktop gets one of its own
  engine="neoc-ci-engine-$(printf '%s' "$HOME" | cksum | cut -d' ' -f1)"
  if [ "$(docker inspect -f '{{.State.Running}}' "$engine" 2>/dev/null)" != true ]; then
    echo "tooling/ci/run.sh: Docker Desktop: starting a native engine for the CI container ($engine)" >&2
    docker rm -f "$engine" >/dev/null 2>&1 || true
    # dockerd on its Unix socket alone (the image's own entry point can add a TCP listener): this wrapper reaches it
    # through `docker exec`, and nothing else can
    docker run -d --privileged --init --name "$engine" \
      -v "$engine:/var/lib/docker" -v /tmp:/tmp -v "$HOME:$HOME" \
      --entrypoint dind docker:dind dockerd --host=unix://"$socket" >/dev/null
    for _ in $(seq 1 60); do docker exec "$engine" docker info >/dev/null 2>&1 && break; sleep 1; done
  fi
  case "$repo/" in
    "$HOME"/* | /tmp/*) ;;
    *) echo "tooling/ci/run.sh: on Docker Desktop the checkout must be under $HOME or /tmp (what $engine mounts)" >&2; exit 2 ;;
  esac
  if ! docker exec "$engine" docker image inspect "$image" >/dev/null 2>&1; then
    echo "tooling/ci/run.sh: loading $image into $engine" >&2
    docker save "$image" | docker exec -i "$engine" docker load >/dev/null
  fi
  exec_env=()
  for name in "${passed[@]}"; do [ -z "${!name+set}" ] || exec_env+=(-e "$name"); done
  exec_tty=()
  [ -t 0 ] && [ -t 1 ] && exec_tty=(-t)
  docker=(docker exec -i ${exec_tty[@]+"${exec_tty[@]}"} ${exec_env[@]+"${exec_env[@]}"} "$engine" docker)
  socket_group="$(docker exec "$engine" stat -c %g "$socket")"
fi

# the socket's group, on the engine's side (GNU stat: on a Mac the engine is the one above)
[ -n "$socket_group" ] || socket_group="$(stat -c %g "$socket")"
tty=()
[ -t 0 ] && [ -t 1 ] && tty=(-t)
env_args=()
for name in "${passed[@]}"; do env_args+=(-e "$name"); done

# --pid host: the engine's process IDs, so two runs on one engine never share an ID (the spec harness names its Compose
# projects by PID, and removes a project whose PID is gone). --init: a process a job orphans is reaped, not left a zombie
# that still answers `kill -0` (the engine runs under an init too).
exec "${docker[@]}" run --rm -i --init ${tty[@]+"${tty[@]}"} \
  --platform linux/amd64 --network host --pid host \
  --user "$(id -u):$(id -g)" --group-add "$socket_group" \
  -v "$socket:$socket" \
  -v /tmp:/tmp \
  -v "$repo:$repo" -w "$repo" \
  -v "$home:$home" -e HOME="$home" \
  -v "$registry/registry:/usr/local/cargo/registry" -v "$registry/git:/usr/local/cargo/git" \
  "${env_args[@]}" \
  "$image" "$@"
