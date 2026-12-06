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
# Starts two nodes (an open one, and one that needs a token), each with its own embedded Postgres in a temp dir, in a
# scrubbed environment that holds only what the nodes need for this run, and stops them, then removes their data, when
# the run ends, passing or not. It refuses to run if the caller has a backing service configured (DATABASE_URL,
# NEOCLOUD_DATABASE_URL, NEOCLOUD_VALKEY_URL, NEOCLOUD_KAFKA_BROKERS, PG*, ...): the scenarios write. It fails when no
# scenario ran, or a path it was given matches no feature.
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

# The scenarios create, change and delete state: never let a node reach a service the caller configured.
for name in $(compgen -e); do
  case "$name" in
    DATABASE_URL | PG[A-Z]* | REDIS_URL | VALKEY_URL | KAFKA_* | NEOCLOUD_DATABASE_URL | NEOCLOUD_TEST_DATABASE_URL \
      | NEOCLOUD_VALKEY_URL | NEOCLOUD_KAFKA_* | NEOCLOUD_SPEC_*)
      echo "$name is set: run.sh runs write scenarios against disposable embedded nodes only; unset it" >&2; exit 2 ;;
  esac
done

work="$(mktemp -d)"
pids=()
names=()

# Stop the nodes (SIGTERM lets a node stop its own Postgres), wait for them, and only then remove their data.
stop() {
  local status=$?
  trap - EXIT INT TERM
  local i pid
  for pid in ${pids[@]+"${pids[@]}"}; do kill "$pid" 2>/dev/null || true; done
  for i in ${!pids[@]}; do
    pid="${pids[$i]}"
    for _ in $(seq 1 100); do kill -0 "$pid" 2>/dev/null || break; sleep 0.3; done
    if kill -0 "$pid" 2>/dev/null; then
      # a node that ignores SIGTERM: stop its database ourselves so nothing outlives the data dir
      local pm="$work/${names[$i]}/postgres/postmaster.pid"
      [ -f "$pm" ] && kill -9 "$(head -1 "$pm")" 2>/dev/null || true
      kill -9 "$pid" 2>/dev/null || true
    fi
    wait "$pid" 2>/dev/null || true
  done
  rm -rf "$work"
  exit "$status"
}
trap stop EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

free_port() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }

# start <name> <api token or ""> [serve flags...]: starts a node in this shell (so its PID is ours to stop), waits until
# /api/healthz answers, and sets NODE_URL. The node gets an explicit environment: nothing is inherited but PATH, and its
# HOME, temp dir and data are under $work. Postgres server binaries are the one shared download (a cache, not state).
NODE_URL=""
start() {
  local name="$1" token="$2"; shift 2
  local port; port="$(free_port)"
  mkdir -p "$work/$name-home" "$work/$name-tmp"
  env -i PATH="$PATH" HOME="$work/$name-home" TMPDIR="$work/$name-tmp" LANG=C.UTF-8 \
    ${GITHUB_TOKEN:+GITHUB_TOKEN="$GITHUB_TOKEN"} \
    NEOCLOUD_POSTGRES_DIR="$cache/postgres-server" \
    ${token:+NEOCLOUD_API_TOKEN="$token"} \
    "$NEOCLOUD_BIN" serve --listen "127.0.0.1:$port" --data-dir "$work/$name" --node "$name" "$@" 2>"$work/$name.log" >/dev/null &
  local pid=$!
  pids+=("$pid")
  names+=("$name")
  for _ in $(seq 1 400); do
    if curl -fs "http://127.0.0.1:$port/api/healthz" >/dev/null 2>&1; then NODE_URL="http://127.0.0.1:$port"; return 0; fi
    kill -0 "$pid" 2>/dev/null || { cat "$work/$name.log" >&2; echo "node $name exited early" >&2; exit 1; }
    sleep 0.3
  done
  cat "$work/$name.log" >&2; echo "node $name did not become healthy" >&2; exit 1
}

export NEOCLOUD_FEATURE_AUTH_TOKEN="feature-secret-token"
export NEOCLOUD_FEATURE_NODE_NAME="feature-open"
start "$NEOCLOUD_FEATURE_NODE_NAME" ""
export NEOCLOUD_FEATURE_NODE_URL="$NODE_URL"
start feature-auth "$NEOCLOUD_FEATURE_AUTH_TOKEN" --cluster-key feature-cluster-key-0123456789
export NEOCLOUD_FEATURE_AUTH_URL="$NODE_URL"
# for tests of this launcher: report the nodes' PIDs and data dir
[ -z "${NEOCLOUD_FEATURE_LAUNCH_REPORT:-}" ] || echo "${pids[*]} $work" >"$NEOCLOUD_FEATURE_LAUNCH_REPORT"

# Paths are given from the repo root, so a path reads the same in a command line, a log and a CI step. With none, run the
# folders that hold features (a surface with none yet is skipped); other arguments are Karate's own options.
cd "$repo"
given=0
for arg in "$@"; do
  if [ -e "$arg" ]; then
    given=1
  elif case "$arg" in -*) false ;; *.feature | */*) true ;; *) false ;; esac; then
    echo "no such feature file or folder: $arg" >&2; exit 1
  fi
done
if [ "$given" = 0 ]; then
  for dir in crates/neocloud/features crates/neocloud/console/features; do
    [ -n "$(find "$dir" -name '*.feature' -not -path '*/support/*' 2>/dev/null | head -1)" ] && set -- "$@" "$dir"
  done
fi

# not `exec`: the trap must stop the nodes
reports="${KARATE_REPORTS:-$repo/target/karate-reports}"
rm -rf "$reports"
code=0
java -jar "$jar" run -g "$here" -f cucumber:json,junit:xml,html -o "$reports" "$@" || code=$?
[ "$code" = 0 ] || exit "$code"

# Karate exits 0 when a name or tag filter, or an empty folder, selects nothing: a run that ran no scenario is not a pass.
ran="$(python3 - "$reports" <<'PY'
import json, sys
from pathlib import Path
count = 0
for path in Path(sys.argv[1]).rglob("*.json"):
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except ValueError:
        continue
    if isinstance(data, list):
        count += sum(1 for feature in data if isinstance(feature, dict)
                     for element in feature.get("elements", []) if element.get("type", "scenario") == "scenario")
print(count)
PY
)"
if [ "$ran" -lt 1 ]; then
  echo "no scenario ran: nothing matched the features, name or tags given" >&2
  exit 1
fi
echo "$ran scenarios ran"
