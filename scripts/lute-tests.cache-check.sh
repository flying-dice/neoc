#!/bin/sh
# Acceptance check for scripts/lute.sh's cache (story 030): that concurrent first runs against an empty cache all
# succeed (the install takes no lock; each installer works in a folder of its own and renames the verified binary into
# place), that a modified binary in the cache is replaced without ever being run, whatever checksum file sits beside it,
# and that an unwritable .tools fails at once with a message naming it.
#
#   scripts/lute-tests.cache-check.sh          (CI runs it after the "Pinned Lute" fetch)
#
# Each check runs a copy of scripts/lute.sh in a throwaway repository layout under a temporary folder, so the real
# .tools cache is never touched. The first two fetch the host's pinned release asset (nothing else is fetched).
# LUTE_CACHE_CHECK_ROUNDS (default 2) sets how many rounds of concurrent installers run; each round runs five.
set -u

here=$(cd "$(dirname "$0")" && pwd)
rounds=${LUTE_CACHE_CHECK_ROUNDS:-2}
CONCURRENT=5

tmp=${TMPDIR:-/tmp}
tmp=${tmp%/}
top=$(mktemp -d "$tmp/lute-cache-check.XXXXXX") || {
  echo "scripts/lute-tests.cache-check.sh: cannot create a temporary folder" >&2
  exit 1
}
cleanup() {
  chmod -R u+w "$top" 2>/dev/null
  rm -rf "$top"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

failures=0
# check <name> <command...>: ok when the command succeeds.
check() {
  name=$1
  shift
  if "$@"; then
    echo "ok    $name"
  else
    echo "FAIL  $name"
    failures=$((failures + 1))
  fi
}

digest() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

# A repository layout holding only a copy of the launcher, so its .tools is this check's own.
fresh() {
  repo="$top/$1"
  mkdir -p "$repo/scripts"
  cp "$here/lute.sh" "$repo/scripts/lute.sh"
  launcher="$repo/scripts/lute.sh"
}

all_succeeded() { [ "$1" -eq 0 ]; }
each_printed() { # a folder holding out.1 .. out.N
  i=1
  while [ "$i" -le "$CONCURRENT" ]; do
    [ -s "$1/out.$i" ] || return 1
    i=$((i + 1))
  done
}
fetched_nothing() { ! grep -q fetching "$1"; }
no_work_folder_left() { [ -z "$(find "$1/.tools" -maxdepth 1 -name '.lute-*')" ]; }

# ---- concurrent installers against an empty cache ----
round=1
last=
while [ "$round" -le "$rounds" ]; do
  fresh "round-$round"
  last="$repo"
  pids=
  i=1
  while [ "$i" -le "$CONCURRENT" ]; do
    sh "$launcher" --version >"$repo/out.$i" 2>"$repo/err.$i" &
    pids="$pids $!"
    i=$((i + 1))
  done
  bad=0
  for pid in $pids; do
    wait "$pid" || bad=$((bad + 1))
  done
  check "round $round: $CONCURRENT concurrent first runs against an empty cache all succeed" all_succeeded "$bad"
  if [ "$bad" -ne 0 ]; then
    cat "$repo"/err.* | sed 's/^/      | /'
  fi
  check "round $round: each of them ran Lute (printed its version)" each_printed "$repo"
  # Cached now: a further run fetches nothing, so what was renamed into place is the pinned binary.
  sh "$launcher" --version >/dev/null 2>"$repo/again.err"
  check "round $round: the binary left in the cache is the pinned one (a further run fetches nothing)" \
    fetched_nothing "$repo/again.err"
  check "round $round: no installer left its work folder behind" no_work_folder_left "$repo"
  round=$((round + 1))
done

# ---- a modified binary in the cache is replaced, never run ----
swapped() { [ "$(digest "$1")" != "$2" ]; }
absent() { [ ! -e "$1" ]; }
printed_not() { case "$1" in *"$2"*) return 1 ;; *) return 0 ;; esac; }
if [ -n "$last" ]; then
  repo="$last"
  launcher="$repo/scripts/lute.sh"
  bin=$(sh "$launcher" --path 2>/dev/null)
  marker="$repo/the-modified-binary-ran"
  rm -f "$marker"
  cat >"$bin.new" <<EOF
#!/bin/sh
echo ran >"$marker"
echo "a modified binary"
EOF
  chmod +x "$bin.new"
  mv -f "$bin.new" "$bin"
  # A checksum file beside it that agrees with the modified binary, as the layout before the pinned digests kept.
  digest "$bin" >"$bin.sha256"
  fake=$(digest "$bin")
  out=$(sh "$launcher" --version 2>"$repo/swap.err")
  status=$?
  check "a modified cached binary, with a matching checksum file beside it, is replaced and Lute then runs" \
    all_succeeded "$status"
  check "the modified binary was never run" absent "$marker"
  check "the cached binary is no longer the modified one" swapped "$bin" "$fake"
  check "the launcher's output is Lute's, not the modified binary's" printed_not "$out" "a modified binary"
  check "the launcher fetched the pinned binary again" grep -q fetching "$repo/swap.err"
fi

# ---- an unwritable .tools fails fast, naming it ----
if [ "$(id -u)" -eq 0 ]; then
  echo "skip  an unwritable .tools fails at once (running as root, which ignores permissions)"
else
  fresh unwritable
  mkdir "$repo/.tools"
  chmod 555 "$repo/.tools"
  sh "$launcher" --version >"$repo/out" 2>"$repo/err" &
  pid=$!
  (
    sleep 20
    kill "$pid" 2>/dev/null
  ) &
  watchdog=$!
  wait "$pid"
  status=$?
  kill "$watchdog" 2>/dev/null
  wait "$watchdog" 2>/dev/null
  # 1 is the launcher's own failure; a run that hung is ended by the watchdog's TERM (143).
  check "an unwritable .tools ends the run at once, with exit 1" test "$status" -eq 1
  check "and the message names the folder" grep -q "cannot write to $repo/.tools" "$repo/err"
  chmod 755 "$repo/.tools"
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures check(s) failed"
  exit 1
fi
echo "all checks pass"
