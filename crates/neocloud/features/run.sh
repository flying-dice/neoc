#!/usr/bin/env bash
# Run NeoCloud's executable specs, the HTTP API's and the console's, with Karate v2 against a locally built `neocloud`
# binary, or a neocloud image, as a black box. One runner, one pinned jar, one launcher: the API features (crates/neocloud/features) call the
# node over HTTP; the console features (crates/neocloud/console/features) drive its console in headless Chrome.
#
#   crates/neocloud/features/run.sh                       # every feature
#   crates/neocloud/features/run.sh crates/neocloud/console/features/037-*.feature   # some of them (paths from the repo root)
#   crates/neocloud/features/run.sh -n "right token"      # Karate's own options (-n scenario name, -t tags) pass through
#
# NEOCLOUD_BIN=/path/to/neocloud uses that binary instead of `cargo build -p neocloud` (which builds the console too:
# build.rs runs `bun run build`, and a debug binary serves dist/ from disk).
# NEOCLOUD_IMAGE=<tag> runs the same features against that image instead: each node is a container of it (the image's own
# embedded Postgres, in the container's own volume; the Postgres server download is the only thing that leaves it), published
# on a loopback port Docker picks. Nothing is built; the image must exist locally (`docker build -f crates/neocloud/Dockerfile`).
# Needs Java 21+ and, for the console, Chrome or Chromium (KARATE_CHROME_EXECUTABLE=<path> if it is not where Karate
# looks; KARATE_CHROME_ARGS="--no-sandbox" on a CI container; KARATE_HEADED=1 to watch it). Karate is a pinned jar,
# downloaded once into ${KARATE_CACHE:-~/.cache/neocloud-features}.
# Starts two nodes (an open one, and one that needs a token), each with its own embedded Postgres in a temp dir (or its own
# container), in a scrubbed environment that holds only what the nodes need for this run, and stops them, then removes
# their data (or their containers and volumes), when the run ends, passing or not. It refuses to run if the caller has a backing service configured (DATABASE_URL,
# NEOCLOUD_DATABASE_URL, NEOCLOUD_VALKEY_URL, NEOCLOUD_KAFKA_BROKERS, PG*, ...): the scenarios write. It fails when no
# scenario ran, or a path it was given matches no feature. Reports go to a fresh directory of its own under
# ${KARATE_REPORTS:-target/karate-reports}: a run never deletes what is already there.
set -euo pipefail
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) echo "crates/neocloud/features/run.sh needs Linux: run this in WSL or the CI image (tooling/ci/run.sh)" >&2; exit 2 ;;
esac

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

image="${NEOCLOUD_IMAGE:-}"
if [ -n "$image" ]; then
  [ -z "${NEOCLOUD_BIN:-}" ] || { echo "NEOCLOUD_IMAGE and NEOCLOUD_BIN are both set: choose the image or the binary" >&2; exit 2; }
  command -v docker >/dev/null || { echo "NEOCLOUD_IMAGE needs docker" >&2; exit 2; }
  docker image inspect "$image" >/dev/null 2>&1 || { echo "image $image does not exist locally: build it first" >&2; exit 2; }
elif [ -z "${NEOCLOUD_BIN:-}" ]; then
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

# Reports first, in a directory this run creates and owns: whatever the caller keeps in KARATE_REPORTS is never touched.
reports_base="${KARATE_REPORTS:-$repo/target/karate-reports}"
mkdir -p "$reports_base"
reports="$(mktemp -d "$reports_base/run.XXXXXX")"

work="$(mktemp -d)"
pids=()
names=()
containers=()

# Stop the nodes (SIGTERM lets a node stop its own Postgres), wait for them, and only then remove their data.
stop() {
  local status=$?
  trap - EXIT INT TERM
  local i pid c
  for c in ${containers[@]+"${containers[@]}"}; do docker stop -t 30 "$c" >/dev/null 2>&1 || true; done
  for c in ${containers[@]+"${containers[@]}"}; do docker rm -f -v "$c" >/dev/null 2>&1 || true; done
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

# wait_healthy <url> <name> <alive command> <log command>: waits until /api/healthz answers at the URL (sets NODE_URL), or
# fails with the node's log when it exits or never answers.
NODE_URL=""
wait_healthy() {
  local url="$1" name="$2"
  for _ in $(seq 1 400); do
    if curl -fs "$url/api/healthz" >/dev/null 2>&1; then NODE_URL="$url"; return 0; fi
    "$3" || { "$4" >&2; echo "node $name exited early" >&2; exit 1; }
    sleep 0.3
  done
  "$4" >&2; echo "node $name did not become healthy" >&2; exit 1
}

# start <name> <api token or ""> [serve flags...]: starts a node and waits until it is healthy (sets NODE_URL). Nothing a
# node needs is inherited from the caller. A binary runs in this shell (so its PID is ours to stop) with only PATH, and
# its HOME, temp dir and data under $work; an image runs as a container of its own, published on a loopback port.
# Postgres server binaries are the one shared download (a cache for the binary, a fresh download for each container).
start() {
  local name="$1" token="$2"; shift 2
  if [ -n "$image" ]; then start_container "$name" "$token" "$@"; else start_process "$name" "$token" "$@"; fi
}

start_container() {
  local name="$1" token="$2"; shift 2
  local id port
  # Ownership is the ID `docker create` returns for the container this run made, never a name or label: a name that
  # clashes makes create fail with nothing registered, so cleanup can only ever touch containers this run created.
  # a Postgres server the caller provides (NEOCLOUD_POSTGRES_DIR, a host folder: the CI image's copy) is mounted read-only,
  # so the node does not download one
  local server=()
  if [ -n "${NEOCLOUD_POSTGRES_DIR:-}" ] && [ -d "$NEOCLOUD_POSTGRES_DIR" ]; then
    server=(-v "$NEOCLOUD_POSTGRES_DIR:$NEOCLOUD_POSTGRES_DIR:ro" -e "NEOCLOUD_POSTGRES_DIR=$NEOCLOUD_POSTGRES_DIR")
  fi
  id="$(docker create --init --pull never --name "neocloud-features-$$-$RANDOM-$name" --label neocloud-features=1 \
    -p 127.0.0.1::8080 ${publish:+-p "$publish"} ${publish_plain:+-p "$publish_plain"} -e "NEOCLOUD_NODE=$name" ${token:+-e "NEOCLOUD_API_TOKEN=$token"} ${GITHUB_TOKEN:+-e GITHUB_TOKEN} \
    ${server[@]+"${server[@]}"} "$image" serve "$@")"
  [ -n "$id" ] || { echo "docker create returned no container ID for node $name" >&2; exit 1; }
  containers+=("$id")
  docker start "$id" >/dev/null
  port="$(docker port "$id" 8080/tcp | head -1 | sed 's/.*://')"
  container_alive() { [ "$(docker inspect -f '{{.State.Running}}' "$id" 2>/dev/null)" = true ]; }
  container_log() { docker logs "$id" 2>&1; }
  wait_healthy "http://127.0.0.1:$port" "$name" container_alive container_log
}

start_process() {
  local name="$1" token="$2"; shift 2
  local port; port="$(free_port)"
  mkdir -p "$work/$name-home" "$work/$name-tmp"
  env -i PATH="$PATH" HOME="$work/$name-home" TMPDIR="$work/$name-tmp" LANG=C.UTF-8 \
    ${GITHUB_TOKEN:+GITHUB_TOKEN="$GITHUB_TOKEN"} \
    NEOCLOUD_POSTGRES_DIR="${NEOCLOUD_POSTGRES_DIR:-$cache/postgres-server}" \
    ${token:+NEOCLOUD_API_TOKEN="$token"} \
    "$NEOCLOUD_BIN" serve --listen "127.0.0.1:$port" --data-dir "$work/$name" --node "$name" "$@" 2>"$work/$name.log" >/dev/null &
  local pid=$!
  pids+=("$pid")
  names+=("$name")
  process_alive() { kill -0 "$pid" 2>/dev/null; }
  process_log() { cat "$work/$name.log"; }
  wait_healthy "http://127.0.0.1:$port" "$name" process_alive process_log
}

export NEOCLOUD_FEATURE_AUTH_TOKEN="feature-secret-token"
export NEOCLOUD_FEATURE_NODE_NAME="feature-open"
# The open node also serves one namespace on a listener of its own (story 045), reached at a loopback port of this
# machine: a container listens on its own port 8081, published there.
# A second namespace has no public URL: the console opens it at its bound port on the console's own host, so a container
# binds the same port it publishes.
ns_port="$(free_port)"; plain_port="$(free_port)"
export NEOCLOUD_FEATURE_NAMESPACE="karate"
export NEOCLOUD_FEATURE_NAMESPACE_URL="http://127.0.0.1:$ns_port"
export NEOCLOUD_FEATURE_PLAIN_NAMESPACE="plain"
export NEOCLOUD_FEATURE_PLAIN_PORT="$plain_port"
if [ -n "$image" ]; then
  ns_listen="0.0.0.0:8081"; plain_listen="0.0.0.0:$plain_port"
  publish="127.0.0.1:$ns_port:8081"; publish_plain="127.0.0.1:$plain_port:$plain_port"
else
  ns_listen="127.0.0.1:$ns_port"; plain_listen="127.0.0.1:$plain_port"; publish=""; publish_plain=""
fi
start "$NEOCLOUD_FEATURE_NODE_NAME" "" \
  --namespace-listen "$NEOCLOUD_FEATURE_NAMESPACE=$ns_listen=$NEOCLOUD_FEATURE_NAMESPACE_URL" \
  --namespace-listen "$NEOCLOUD_FEATURE_PLAIN_NAMESPACE=$plain_listen"
publish=""; publish_plain=""
export NEOCLOUD_FEATURE_NODE_URL="$NODE_URL"
start feature-auth "$NEOCLOUD_FEATURE_AUTH_TOKEN" --cluster-key feature-cluster-key-0123456789
export NEOCLOUD_FEATURE_AUTH_URL="$NODE_URL"
# for tests of this launcher: report the nodes' PIDs (or containers), and the data dir
[ -z "${NEOCLOUD_FEATURE_LAUNCH_REPORT:-}" ] || echo "${pids[*]-}${containers[*]-} $work" >"$NEOCLOUD_FEATURE_LAUNCH_REPORT"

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
echo "$ran scenarios ran; reports in $reports"
