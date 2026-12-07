#!/bin/sh
# The pinned Lute that runs this repository's Luau tooling (story 030's scoreboard first): Lute v1.0.0's own release
# binary for this host, fetched once, checked against the digest pinned below and cached under .tools/lute-1.0.0
# (ignored by git, and outside target/, which `cargo clean` and CI's Rust cache prune).
#
#   scripts/lute.sh --path            print the cached binary's path (fetching it first if needed)
#   scripts/lute.sh <lute args...>    run it: scripts/lute.sh run scripts/lute-tests.luau --at-least 25
#
# Lute stays the independent runner for any gate that judges neoc, so a broken neoc cannot pass itself; the tooling is
# written to run unchanged on neoc too (story 030, "Decisions made along the way"). scripts/lute.ps1 is the same for
# PowerShell on Windows. Nothing but the four pinned assets is ever fetched; a digest mismatch refuses to run, and only
# the `lute` binary is taken from the archive, which is unpacked into a fresh, empty folder.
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

# The release's own digests (its metadata), one per asset.
exe=lute
case "$os-$arch" in
  linux-aarch64) sha=78638a2013f38e365b31272b60853eb74dc0e0e425a71d806c4930ebd004b318 ;;
  linux-x86_64) sha=de7a6dab06b21df572c49257ec24a4cf1ecd54fb854de856aa377a1188255c95 ;;
  macos-aarch64) sha=6d120b5d2804e62ab2453565e755d022bd6902307cabcd0fedb4cdcbd4251e84 ;;
  windows-x86_64) sha=4f5de7cb1844d0df4e5796ad08d485ce7b6c35f7ba8d54046c7e7a12e7c28d92 exe=lute.exe ;;
  *)
    echo "scripts/lute.sh: Lute v$VERSION has no release binary for $os $arch; it is published for Linux (aarch64, x86_64), macOS (aarch64) and Windows (x86_64)" >&2
    exit 2
    ;;
esac
asset="lute-$os-$arch.zip"

repo=$(cd "$(dirname "$0")/.." && pwd)
tools="$repo/.tools"
dir="$tools/lute-$VERSION"
bin="$dir/$exe"

digest() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

fetch() {
  mkdir -p "$tools"
  work=$(mktemp -d "$tools/.lute-$VERSION.XXXXXX")
  trap 'rm -rf "$work"' EXIT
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
  mkdir "$work/unpacked" "$work/install"
  unzip -q "$work/$asset" -d "$work/unpacked"
  if [ ! -f "$work/unpacked/$exe" ]; then
    echo "scripts/lute.sh: $asset has no $exe at its top level" >&2
    exit 1
  fi
  mv "$work/unpacked/$exe" "$work/install/$exe"
  chmod +x "$work/install/$exe"
  digest "$work/install/$exe" >"$work/install/$exe.sha256"
  # Another run may have installed it meanwhile: keep the first, which was checked the same way (should both get past
  # the test, the second lands inside the first as `install/`, which is removed).
  [ -e "$dir" ] || mv "$work/install" "$dir"
  rm -rf "$work" "$dir/install"
  trap - EXIT
}

# A cached binary is used only if it is still the one that was checked when it was installed.
if [ ! -f "$bin" ] || [ ! -f "$bin.sha256" ] || [ "$(digest "$bin")" != "$(cat "$bin.sha256")" ]; then
  rm -rf "$dir"
  fetch
fi

if [ "${1-}" = --path ]; then
  echo "$bin"
  exit 0
fi
exec "$bin" "$@"
