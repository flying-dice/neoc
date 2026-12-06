#!/usr/bin/env bash
# Run NeoCloud's executable specs, the HTTP API's and the console's, with Karate v2 against a locally built `neocloud`
# binary, as a black box. One runner, one pinned jar, one launcher: the API features (crates/neocloud/features) call the
# node over HTTP; the console features (crates/neocloud/console/features) drive its console in headless Chrome.
#
#   crates/neocloud/features/run.sh                       # every feature
#   crates/neocloud/features/run.sh crates/neocloud/console/features/037-*.feature   # some of them (paths from the repo root)
#   crates/neocloud/features/run.sh -n "right token"      # Karate's own options (-n scenario name, -t tags) pass through
#
# NEOCLOUD_BIN=/path/to/neocloud uses that binary instead of `cargo build -p neocloud` (which builds the console too:
# build.rs runs `bun run build`, and a debug binary serves dist/ from disk).
# Needs Java 21+ and, for the console, Chrome or Chromium (KARATE_CHROME_EXECUTABLE=<path> if it is not where Karate
# looks; KARATE_CHROME_ARGS="--no-sandbox" on a CI container; KARATE_HEADED=1 to watch it). Karate is a pinned jar,
# downloaded once into ${KARATE_CACHE:-~/.cache/neocloud-features}.
# Starts two nodes with their own embedded Postgres in a temp dir (an open one, and one that needs a token) and
# stops them when the run ends.
set -euo pipefail

KARATE_VERSION=2.1.4
KARATE_SHA256=1f743f4acc56526b39bd88c84bfe4491c46d5e94f4ab5a38c437c9400dbc2488
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
cache="${KARATE_CACHE:-$HOME/.cache/neocloud-features}"
jar="$cache/karate-$KARATE_VERSION.jar"

sha256() { if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi; }

if [ ! -f "$jar" ]; then
  mkdir -p "$cache"
  curl -fsSL -o "$jar.part" "https://github.com/karatelabs/karate/releases/download/v$KARATE_VERSION/karate-$KARATE_VERSION.jar"
  [ "$(sha256 "$jar.part")" = "$KARATE_SHA256" ] || { echo "karate-$KARATE_VERSION.jar does not match its pinned checksum" >&2; rm -f "$jar.part"; exit 1; }
  mv "$jar.part" "$jar"
fi

if [ -z "${NEOCLOUD_BIN:-}" ]; then
  (cd "$repo" && cargo build -p neocloud)
  NEOCLOUD_BIN="$(cd "$repo" && cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/debug/neocloud"
fi

work="$(mktemp -d)"
pids=()
stop() { for pid in ${pids[@]+"${pids[@]}"}; do kill "$pid" 2>/dev/null || true; done; wait 2>/dev/null || true; rm -rf "$work"; }
trap stop EXIT

free_port() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }

# start <name> <extra env assignment or -> [serve flags...]: waits until /api/healthz answers, prints the node's URL
start() {
  local name="$1" token="$2"; shift 2
  local port; port="$(free_port)"
  env -u LUA_PATH -u LUA_CPATH ${token:+NEOCLOUD_API_TOKEN="$token"} \
    "$NEOCLOUD_BIN" serve --listen "127.0.0.1:$port" --data-dir "$work/$name" --node "$name" "$@" 2>"$work/$name.log" >/dev/null &
  pids+=($!)
  for _ in $(seq 1 400); do
    curl -fs "http://127.0.0.1:$port/api/healthz" >/dev/null 2>&1 && { echo "http://127.0.0.1:$port"; return; }
    kill -0 "$!" 2>/dev/null || { cat "$work/$name.log" >&2; echo "node $name exited early" >&2; exit 1; }
    sleep 0.3
  done
  cat "$work/$name.log" >&2; echo "node $name did not become healthy" >&2; exit 1
}

export NEOCLOUD_FEATURE_AUTH_TOKEN="feature-secret-token"
export NEOCLOUD_FEATURE_NODE_NAME="feature-open"
export NEOCLOUD_FEATURE_NODE_URL; NEOCLOUD_FEATURE_NODE_URL="$(start "$NEOCLOUD_FEATURE_NODE_NAME" "")"
export NEOCLOUD_FEATURE_AUTH_URL; NEOCLOUD_FEATURE_AUTH_URL="$(start feature-auth "$NEOCLOUD_FEATURE_AUTH_TOKEN" --cluster-key feature-cluster-key-0123456789)"

# Paths are given from the repo root, so a path reads the same in a command line, a log and a CI step. With none, run the
# folders that hold features (a surface with none yet is skipped); other arguments are Karate's own options.
cd "$repo"
given=0
for arg in "$@"; do [ -e "$arg" ] && given=1; done
if [ "$given" = 0 ]; then
  for dir in crates/neocloud/features crates/neocloud/console/features; do
    [ -n "$(find "$dir" -name '*.feature' -not -path '*/support/*' 2>/dev/null | head -1)" ] && set -- "$@" "$dir"
  done
fi
# not `exec`: the trap must stop the nodes
java -jar "$jar" run -g "$here" -f cucumber:json,junit:xml,html -o "${KARATE_REPORTS:-$repo/target/karate-reports}" "$@"
