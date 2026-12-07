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
# run. scripts/lute-tests.cache-check.sh uses it, so a cache check on a restored cache downloads nothing.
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
# at once, naming the path, and nothing waits on anything. scripts/lute-tests.cache-check.sh proves all of this.
# An install says "fetching" on stderr when it downloads the zip and "unpacking" when it reads the one LUTE_ARCHIVE names.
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
exec "$bin" "$@"
