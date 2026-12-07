#!/bin/sh
# Acceptance check for scripts/lute.sh's cache (story 030): that concurrent first runs against an empty cache all
# succeed (the install takes no lock; each installer works in a folder of its own and renames the verified binary into
# place), that a modified binary in the cache is replaced without ever being run, whatever checksum file sits beside it,
# and that an unwritable .tools fails at once with a message naming it.
#
#   scripts/lute-tests.cache-check.sh          (CI runs it after the "Pinned Lute" fetch)
#   LUTE_ARCHIVE=$(scripts/lute.sh --archive) scripts/lute-tests.cache-check.sh
#
# Each check runs a copy of scripts/lute.sh in a throwaway repository layout under a temporary folder, so the real
# .tools cache is never touched. Every install in it reads the pinned release zip from one local copy (scripts/lute.sh's
# LUTE_ARCHIVE override), so the check makes no request however many installers it runs: with LUTE_ARCHIVE set (CI
# passes the zip its cache restored) it downloads nothing at all; without it, the zip is downloaded once, before the
# checked rounds, into the temporary folder. The launcher still checks that zip against the pinned zip digest and the
# binary inside it against the pinned binary digest on every install, so both checks are exercised. Nothing but the
# host's pinned release asset is ever fetched.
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

# The one local copy of the pinned zip every installer below reads: the caller's, or one download made now.
if [ -z "${LUTE_ARCHIVE:-}" ]; then
  mkdir -p "$top/download/scripts"
  cp "$here/lute.sh" "$top/download/scripts/lute.sh"
  LUTE_ARCHIVE=$(sh "$top/download/scripts/lute.sh" --archive) || {
    echo "scripts/lute-tests.cache-check.sh: could not obtain the pinned Lute release zip" >&2
    exit 1
  }
fi
export LUTE_ARCHIVE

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
# What the launches' stderr (err.1 .. err.N in a folder) must show: none downloaded, and at least one unpacked the local
# zip. Not every launch installs: one that starts after another has put the binary in the cache finds it, runs it, and
# says nothing, correctly, so how many install depends on timing. What does not depend on it is that the cache began
# empty, so the first launch to need the binary installs it, from the local zip; the count of launches that did is only
# ever at least one.
installed_some() {
  i=1
  while [ "$i" -le "$2" ]; do
    installed "$1/err.$i" && downloaded_nothing "$1"/err.* && return 0
    i=$((i + 1))
  done
  return 1
}
rejects() { ! "$@"; }
each_printed() { # a folder holding out.1 .. out.N
  i=1
  while [ "$i" -le "$CONCURRENT" ]; do
    [ -s "$1/out.$i" ] || return 1
    i=$((i + 1))
  done
}
# An install that read the local zip says "unpacking"; one that downloaded says "fetching", which must never appear.
installed() { grep -q unpacking "$1"; }
installed_nothing() { ! grep -q unpacking "$1" && ! grep -q fetching "$1"; }
downloaded_nothing() { ! cat "$@" | grep -q fetching; }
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
  check "round $round: at least one of them installed from the local zip, none downloaded" \
    installed_some "$repo" "$CONCURRENT"
  # Cached now: a further run installs nothing, so what was renamed into place is the pinned binary.
  sh "$launcher" --version >/dev/null 2>"$repo/again.err"
  check "round $round: the binary left in the cache is the pinned one (a further run installs nothing)" \
    installed_nothing "$repo/again.err"
  check "round $round: no installer left its work folder behind" no_work_folder_left "$repo"
  round=$((round + 1))
done

# ---- a worker delayed until the cache is populated passes ----
# The race this closes: a launch that starts after another has installed finds the binary and says nothing. Forced here
# rather than waited for: launch 1 runs to the end (it installs), and only then does launch 2 start, so it always finds
# a populated cache. The acceptance rule used for the concurrent rounds must pass them together (both succeeded, one
# installed, none downloaded), and must still refuse launches among which none installed.
fresh delayed
sh "$launcher" --version >"$repo/out.1" 2>"$repo/err.1"
first=$?
sh "$launcher" --version >"$repo/out.2" 2>"$repo/err.2"
second=$?
check "a worker delayed until the cache is populated runs Lute and succeeds" all_succeeded "$((first + second))"
check "the delayed worker installed nothing" installed_nothing "$repo/err.2"
check "launches of which the first installed and the delayed one did not are accepted" installed_some "$repo" 2
mkdir "$repo/only-delayed"
cp "$repo/err.2" "$repo/only-delayed/err.1"
check "launches of which none installed are not accepted" rejects installed_some "$repo/only-delayed" 1

# ---- a modified binary in the cache is replaced, never run ----
swapped() { [ "$(digest "$1")" != "$2" ]; }
absent() { [ ! -e "$1" ]; }
printed_not() { case "$1" in *"$2"*) return 1 ;; *) return 0 ;; esac; }
if [ -n "$last" ]; then
  repo="$last"
  launcher="$repo/scripts/lute.sh"
  # The launcher's own answer, trusted only if it succeeded and names a file inside this check's temporary cache: an
  # empty or foreign path would send the fixture below (and its .sha256) into the caller's working directory.
  bin=$(sh "$launcher" --path 2>"$repo/path.err") || bin=
  case "$bin" in
    *..*) bin= ;;
    "$repo"/.tools/*) ;;
    *) bin= ;;
  esac
  if [ -z "$bin" ] || [ ! -f "$bin" ]; then
    echo "FAIL  the launcher gave no cached binary inside $repo/.tools to modify, so the modified-binary check cannot run"
    sed 's/^/      | /' "$repo/path.err"
    failures=$((failures + 1))
  else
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
    check "the launcher installed the pinned binary again, from the local zip" installed "$repo/swap.err"
    check "and downloaded nothing" downloaded_nothing "$repo/swap.err"
  fi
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
