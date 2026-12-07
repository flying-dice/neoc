#!/bin/sh
# The pinned Lute that runs this repository's Luau tooling (story 030's scoreboard first): Lute v1.0.0's own release
# binary for this host, fetched once, checked against the digests pinned below and cached under
# .tools/lute-1.0.0-<os>-<arch> (ignored by git, and outside target/, which `cargo clean` and CI's Rust cache prune).
#
#   scripts/lute.sh --path            print the cached binary's path (fetching it first if needed)
#   scripts/lute.sh <lute args...>    run it: scripts/lute.sh run scripts/lute-tests.luau --at-least 25
#
# Lute stays the independent runner for any gate that judges neoc, so a broken neoc cannot pass itself; the tooling is
# written to run unchanged on neoc too (story 030, "Decisions made along the way"). scripts/lute.ps1 is the same for
# PowerShell on Windows. Nothing but the four pinned assets is ever fetched; a digest mismatch refuses to run, and only
# the `lute` binary is taken from the archive, which is unpacked into a fresh, empty folder.
#
# Every run checks the cached binary against this host's pinned binary digest, so a binary that changed, or one cached
# for another platform or another pin, is a miss and is fetched again. Installs are serialised by a lock (a directory,
# which `mkdir` creates atomically), the cache is checked again once the lock is held, and the binary is put in place
# by a rename on the same file system, so concurrent runs never see, or delete, each other's half-done install.
set -eu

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
lock="$tools/lute-$VERSION-$platform.lock"
# A lock older than this (minutes) is taken to be left behind by a run that died without removing it.
STALE_MINUTES=10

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

held=
work=
cleanup() {
  if [ -n "$work" ]; then rm -rf "$work"; fi
  if [ -n "$held" ]; then rm -rf "$lock"; fi
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# Whether the lock was left behind: the run that took it is gone, or it has been held longer than any install takes.
stale() {
  owner=$(cat "$lock/pid" 2>/dev/null) || owner=
  if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; then
    return 0
  fi
  [ -n "$(find "$lock" -maxdepth 0 -mmin +"$STALE_MINUTES" 2>/dev/null)" ]
}

acquire() {
  mkdir -p "$tools"
  said=
  while ! mkdir "$lock" 2>/dev/null; do
    if stale; then
      # Moved aside before it is removed: a rename is atomic, so of several runs that find it stale only one removes it.
      if mv "$lock" "$lock.stale.$$" 2>/dev/null; then
        rm -rf "$lock.stale.$$"
      fi
      continue
    fi
    if [ -z "$said" ]; then
      echo "scripts/lute.sh: waiting for another run to install Lute v$VERSION (lock $lock)" >&2
      said=1
    fi
    sleep 1
  done
  held=1
  echo $$ >"$lock/pid"
}

release() {
  rm -rf "$lock"
  held=
}

# Fetches, checks and installs the binary; called with the lock held.
fetch() {
  work=$(mktemp -d "$tools/.lute-$VERSION-$platform.XXXXXX")
  echo "scripts/lute.sh: fetching Lute v$VERSION ($asset)" >&2
  if ! curl --fail --silent --show-error --location --retry 3 --output "$work/$asset" "$BASE/$asset"; then
    echo "scripts/lute.sh: could not fetch $BASE/$asset" >&2
    exit 1
  fi
  got=$(digest "$work/$asset")
  if [ "$got" != "$sha" ]; then
    echo "scripts/lute.sh: refusing to run $asset: its SHA-256 is $got, the pinned digest is $sha" >&2
    exit 1
  fi
  mkdir "$work/unpacked"
  unzip -q "$work/$asset" -d "$work/unpacked"
  if [ ! -f "$work/unpacked/$exe" ]; then
    echo "scripts/lute.sh: $asset has no $exe at its top level" >&2
    exit 1
  fi
  got=$(digest "$work/unpacked/$exe")
  if [ "$got" != "$binsha" ]; then
    echo "scripts/lute.sh: refusing to run $exe from $asset: its SHA-256 is $got, the pinned digest is $binsha" >&2
    exit 1
  fi
  chmod +x "$work/unpacked/$exe"
  mkdir -p "$dir"
  # The work folder is inside .tools, on the same file system, so this is a rename: atomic, replacing any binary there.
  mv -f "$work/unpacked/$exe" "$bin"
  rm -rf "$work"
  work=
}

if ! cached; then
  acquire
  # Another run may have installed it while this one waited.
  if ! cached; then
    fetch
  fi
  release
fi

if [ "${1-}" = --path ]; then
  echo "$bin"
  exit 0
fi
trap - EXIT HUP INT TERM
exec "$bin" "$@"
