#!/bin/sh
# The pinned Lute that runs this repository's Luau tooling (story 030's scoreboard first): Lute v1.0.0's own release
# binary for this host, fetched once, checked against the digests pinned below and cached under
# .tools/lute-1.0.0-<os>-<arch> (ignored by git, and outside target/, which `cargo clean` and CI's Rust cache prune).
#
#   scripts/lute.sh --path            print the cached binary's path (fetching it first if needed)
#   scripts/lute.sh <lute args...>    run it: scripts/lute.sh run scripts/lute-tests.luau --at-least 25
#   scripts/lute.sh --archive         print the path of the pinned release zip, kept beside the binary in .tools as
#                                     lute-1.0.0-<os>-<arch>.zip (fetching and checking it first if needed)
#
# LUTE_ARCHIVE=/path/to/lute-<os>-<arch>.zip makes an install read the zip from that path instead of downloading it, so
# one local copy (what --archive prints, which CI caches) can feed any number of installs without touching the network.
# The override only changes where the zip comes from (an install copies it into its own work folder, and checks and
# unpacks that copy, so a file that changes after the check is never what is unpacked): it is still checked against the pinned zip digest, and the binary
# inside it against the pinned binary digest, exactly as a downloaded one is, and a path that is not a file stops the
# run. scripts/lute-tests.cache-check.luau uses it, so a cache check on a restored cache downloads nothing.
#
# Lute stays the independent runner for any gate that judges neoc, so a broken neoc cannot pass itself; the tooling is
# written to run unchanged on neoc too (story 030, "Decisions made along the way"). scripts/lute.ps1 is the same for
# PowerShell on Windows. Nothing but the four pinned assets is ever fetched; a digest mismatch refuses to run, and only
# the `lute` binary is taken from the archive, which is unpacked into a fresh, empty folder.
#
# Every run checks the cached binary against this host's pinned binary digest, so a binary that changed, or one cached
# for another platform or another pin, is a miss and is fetched again, and the modified one is never run. There is no
# lock: each installer downloads, unpacks and verifies in a unique folder of its own inside .tools, then puts the
# binary in place with one rename over the final path (atomic on one file system; a run already executing the old file
# keeps it). Concurrent installers all verify the same pinned digest, so they put byte-identical files there and
# whichever rename lands last is still correct. A file system error (an unwritable .tools, a full disk) stops the run
# at once, naming the path, and nothing waits on anything. scripts/lute-tests.cache-check.luau proves all of this.
# An install says "fetching" on stderr when it downloads the zip and "unpacking" when it reads the one LUTE_ARCHIVE names.
#
# The scoreboard and its self-check (scripts/lute-tests.luau, scripts/lute-tests.check.luau, however Lute is asked to run
# them) are run with a completion
# check, a defensive one: Lute v1.0.0 has been shown to end a run early with status 0 when a script waits on a child VM
# (.issues/lute/a-child-vm-call-can-end-the-run-early.md), and a gate that read only the exit status would pass a run
# that stopped before its verdict. Whenever the launcher runs either script it chooses a nonce, passes `--nonce <token>`
# last, and trusts the run only when its last line is `lute-gate: done <nonce>`, which the script prints once it has its
# verdict; with `--at-least N` it also needs a `Passing: P / T` line with P >= N. It checks both whatever Lute's exit
# status was, fails (status 1, saying why on stderr) when either is missing, strips the record from what it prints, and
# otherwise exits with the script's own status (a usage refusal, status 2, is passed through: nothing ran).
# scripts/lute.check.sh proves the check on a stand-in Lute. LUTE_SH_FUNCTIONS_ONLY=1 makes the file define its functions
# and stop, for that check; it runs nothing and fetches nothing.
set -eu

# Whether the arguments run a gate script. Lute's own options are not parsed (they take operands, and `run` is optional),
# so the rule is one that cannot be bypassed: the run is gated when any argument names a gate script, that is, when its
# last path component, less trailing slashes and a `.luau` extension, is `lute-tests`, `lute-tests.check` or `lute-paired` (the story 037 gate). Two things
# run no script and are left alone: a first argument that is another Lute command (`lint`, `check`, `compile`, `setup`,
# ...: anything but `run`, `pkg run` or a path), and `--help`, `-h` or `--version` before the gate script (after it, such a
# word is the script's or an option's operand, `--json -h`, and the run is still gated).
lute_gate_applies() {
  case "${1:-}" in
    pkg) [ "${2:-}" = run ] || return 1 ;;
    run | */* | *.luau) ;;
    -*) ;;
    lute-tests | lute-tests.check | lute-paired) ;;
    *) return 1 ;;
  esac
  gate_hit=
  for gate_arg in "$@"; do
    case "$gate_arg" in
      --help | -h | --version) [ -n "$gate_hit" ] || return 1 ;;
    esac
    while :; do
      case "$gate_arg" in
        */) gate_arg=${gate_arg%/} ;;
        *) break ;;
      esac
    done
    gate_arg=${gate_arg##*/}
    gate_arg=${gate_arg%.luau}
    case "$gate_arg" in
      lute-tests | lute-tests.check | lute-paired) gate_hit=1 ;;
    esac
  done
  [ -n "$gate_hit" ]
}

# Stops the gated run on a signal: forwards it to Lute, waits for it, removes the capture file, exits with `$1`.
lute_gate_cancel() {
  trap '' INT TERM HUP
  kill -TERM "$gate_pid" 2>/dev/null || true
  wait "$gate_pid" 2>/dev/null || true
  rm -f "$gate_out"
  exit "$1"
}

# `lute_gated_run <lute> <lute args...>`: runs Lute with a nonce after the arguments and checks the completion record.
# It replaces the shell's EXIT, INT, TERM and HUP traps while Lute runs and clears them after, so it is called where that
# is harmless: as the launcher's last step (`lute_dispatch` exits after it, and a signal to the launcher reaches these
# traps) or in a subshell. Saving and restoring the caller's traps instead is unsafe: bash 5 shows a parent's traps
# inside a subshell, and restoring them there would arm the parent's EXIT trap in the subshell.
lute_gated_run() {
  gate_lute=$1
  shift
  gate_nonce=$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
  gate_out=$(mktemp "${TMPDIR:-/tmp}/lute-gate.XXXXXX") || {
    echo "scripts/lute.sh: cannot make a temporary file to check the run's completion" >&2
    return 1
  }
  # the floor the caller asked for, if any: the operand of the script's own --at-least
  gate_floor=
  gate_prev=
  for gate_word in "$@"; do
    if [ "$gate_prev" = --at-least ]; then gate_floor=$gate_word; fi
    gate_prev=$gate_word
  done
  # Lute runs in the background so that a signal to the launcher reaches it (its stdin stays the launcher's)
  trap 'rm -f "$gate_out"' EXIT
  trap 'lute_gate_cancel 130' INT
  trap 'lute_gate_cancel 143' TERM
  trap 'lute_gate_cancel 129' HUP
  gate_status=0
  "$gate_lute" "$@" --nonce "$gate_nonce" >"$gate_out" <&0 &
  gate_pid=$!
  wait "$gate_pid" || gate_status=$?
  trap - EXIT INT TERM HUP
  if [ "$gate_status" -eq 2 ]; then
    cat "$gate_out"
    rm -f "$gate_out"
    return 2
  fi
  gate_why=
  gate_complete=
  if [ "$(tail -n 1 "$gate_out")" != "lute-gate: done $gate_nonce" ]; then
    gate_why="the run did not end with its completion record 'lute-gate: done $gate_nonce' (exit status $gate_status): it was cut short"
  else
    gate_complete=1
    if [ -n "$gate_floor" ]; then
      gate_passing=$(sed -n 's/^Passing: \([0-9][0-9]*\) \/ [0-9][0-9]*$/\1/p' "$gate_out" | tail -n 1)
      if [ -z "$gate_passing" ]; then
        gate_why="no 'Passing: N / M' line in the run's output"
      elif [ "$gate_passing" -lt "$gate_floor" ]; then
        gate_why="$gate_passing pass, fewer than the floor of $gate_floor"
      fi
    fi
  fi
  if [ -n "$gate_why" ]; then
    # the verified record is stripped here too: what is printed is what the script printed
    if [ -n "$gate_complete" ]; then sed '$d' "$gate_out"; else cat "$gate_out"; fi
    rm -f "$gate_out"
    echo "scripts/lute.sh: FAILED: $gate_why" >&2
    return 1
  fi
  sed '$d' "$gate_out"
  rm -f "$gate_out"
  return "$gate_status"
}

# `lute_dispatch <lute> <lute args...>`: what the launcher does with the pinned binary once it has it: a gate script is
# run with the completion check, anything else is Lute's own run.
lute_dispatch() {
  gate_bin=$1
  shift
  if lute_gate_applies "$@"; then
    gate_result=0
    lute_gated_run "$gate_bin" "$@" || gate_result=$?
    exit "$gate_result"
  fi
  exec "$gate_bin" "$@"
}

if [ -n "${LUTE_SH_FUNCTIONS_ONLY-}" ]; then
  # shellcheck disable=SC2317  # sourced: `return` ends the file; run: `exit` does
  return 0 2>/dev/null || exit 0
fi

VERSION=1.0.0
BASE="https://github.com/luau-lang/lute/releases/download/v$VERSION"

case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  MINGW* | MSYS* | CYGWIN*) os=windows ;;
  *) os="unsupported ($(uname -s))" ;;
esac
case "$(uname -m)" in
  arm64 | aarch64) arch=aarch64 ;;
  x86_64 | amd64) arch=x86_64 ;;
  *) arch="unsupported ($(uname -m))" ;;
esac

# For each asset: the release's own digest of the zip (its metadata), then the digest of the binary inside it.
exe=lute
case "$os-$arch" in
  linux-aarch64)
    sha=78638a2013f38e365b31272b60853eb74dc0e0e425a71d806c4930ebd004b318
    binsha=c234850e8a27354607267eb256507db54cd79457f3b7f97d374b2c1d9ca0d088
    ;;
  linux-x86_64)
    sha=de7a6dab06b21df572c49257ec24a4cf1ecd54fb854de856aa377a1188255c95
    binsha=93a37a76e9419079c65f2f5934537520041b201c934ad386eb4087311e32bf57
    ;;
  macos-aarch64)
    sha=6d120b5d2804e62ab2453565e755d022bd6902307cabcd0fedb4cdcbd4251e84
    binsha=81b7c90607eee182218483668d11ca0181a463f3a7a9b95f911df3e965f03aef
    ;;
  windows-x86_64)
    sha=4f5de7cb1844d0df4e5796ad08d485ce7b6c35f7ba8d54046c7e7a12e7c28d92
    binsha=f770f4e595872edbf393158f9e5b94c3d2ae03e0a86ae09a4ed65fc60d976709
    exe=lute.exe
    ;;
  *)
    echo "scripts/lute.sh: Lute v$VERSION has no release binary for $os $arch; it is published for Linux (aarch64, x86_64), macOS (aarch64) and Windows (x86_64)" >&2
    exit 2
    ;;
esac
platform="$os-$arch"
asset="lute-$platform.zip"

repo=$(cd "$(dirname "$0")/.." && pwd)
tools="$repo/.tools"
dir="$tools/lute-$VERSION-$platform"
bin="$dir/$exe"
kept="$tools/lute-$VERSION-$platform.zip"

digest() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

# Whether the cached binary is the one pinned for this host.
cached() {
  [ -f "$bin" ] && [ "$(digest "$bin")" = "$binsha" ]
}

work=
cleanup() {
  if [ -n "$work" ]; then rm -rf "$work"; fi
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Stops at once, saying what could not be done.
fail() {
  echo "scripts/lute.sh: $*" >&2
  exit 1
}

# Downloads the release zip to $1 and refuses it unless it is the pinned one.
download() {
  echo "scripts/lute.sh: fetching Lute v$VERSION ($asset)" >&2
  if ! curl --fail --silent --show-error --location --retry 3 --output "$1" "$BASE/$asset"; then
    fail "could not fetch $BASE/$asset"
  fi
  got=$(digest "$1")
  if [ "$got" != "$sha" ]; then
    fail "refusing to run $asset: its SHA-256 is $got, the pinned digest is $sha"
  fi
}

# Makes a folder of this run's own inside .tools, and sets $work to it.
workfolder() {
  mkdir -p "$tools" || fail "cannot create $tools to cache Lute v$VERSION in"
  work=$(mktemp -d "$tools/.lute-$VERSION-$platform.XXXXXX") ||
    fail "cannot write to $tools to cache Lute v$VERSION (is it writable?)"
}

# Stops unless $1 (shown as $2) is the pinned zip.
check_zip() {
  got=$(digest "$1")
  if [ "$got" != "$sha" ]; then
    fail "refusing to run $2: its SHA-256 is $got, the pinned digest is $sha"
  fi
}

# Stops unless LUTE_ARCHIVE names a file.
check_override() {
  [ -f "$LUTE_ARCHIVE" ] || fail "LUTE_ARCHIVE is $LUTE_ARCHIVE, which is not a file"
}

# Fetches, checks and installs the binary, in a folder of this run's own. The zip is downloaded or, with LUTE_ARCHIVE
# set, read from that path; either way it is checked against the same pinned digest, and so is the binary inside it.
fetch() {
  workfolder
  zip="$work/$asset"
  if [ -n "${LUTE_ARCHIVE-}" ]; then
    echo "scripts/lute.sh: unpacking Lute v$VERSION ($asset) from $LUTE_ARCHIVE" >&2
    check_override
    # Hash and unpack one private copy, never the path the caller gave: the file at that path can change between the
    # check and the unpack, and what is checked must be what is unpacked.
    cp "$LUTE_ARCHIVE" "$zip" || fail "cannot read $LUTE_ARCHIVE into $work"
    check_zip "$zip" "$LUTE_ARCHIVE"
  else
    download "$zip"
  fi
  mkdir "$work/unpacked" || fail "cannot create $work/unpacked"
  unzip -q "$zip" -d "$work/unpacked" || fail "cannot unpack $zip into $work/unpacked"
  if [ ! -f "$work/unpacked/$exe" ]; then
    fail "$asset has no $exe at its top level"
  fi
  got=$(digest "$work/unpacked/$exe")
  if [ "$got" != "$binsha" ]; then
    fail "refusing to run $exe from $asset: its SHA-256 is $got, the pinned digest is $binsha"
  fi
  chmod +x "$work/unpacked/$exe" || fail "cannot make $work/unpacked/$exe executable"
  mkdir -p "$dir" || fail "cannot create $dir"
  # The work folder is inside .tools, on the same file system, so this is a rename(2): atomic, replacing any binary
  # there, and a run already executing the old file keeps it. A concurrent installer's rename may land after this one;
  # both files are the pinned binary, byte for byte.
  mv -f "$work/unpacked/$exe" "$bin" || fail "cannot install $bin"
  rm -rf "$work"
  work=
}

# Prints the path of the pinned zip: LUTE_ARCHIVE's, once checked, or the one kept in .tools, downloaded and kept (by
# one rename of the checked file) when it is absent or is not the pinned one.
archive() {
  if [ -n "${LUTE_ARCHIVE-}" ]; then
    check_override
    check_zip "$LUTE_ARCHIVE" "$LUTE_ARCHIVE"
    echo "$LUTE_ARCHIVE"
    return
  fi
  if [ ! -f "$kept" ] || [ "$(digest "$kept")" != "$sha" ]; then
    workfolder
    download "$work/$asset"
    mv -f "$work/$asset" "$kept" || fail "cannot keep $kept"
    rm -rf "$work"
    work=
  fi
  echo "$kept"
}

if [ "${1-}" = --archive ]; then
  archive
  exit 0
fi

if ! cached; then
  fetch
fi

if [ "${1-}" = --path ]; then
  echo "$bin"
  exit 0
fi
trap - EXIT HUP INT TERM
lute_dispatch "$bin" "$@"
