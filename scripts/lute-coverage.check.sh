#!/usr/bin/env bash
# The markers below hold backquotes as Rust comments do (SC2016), and outputs are indented with sed (SC2001).
# shellcheck disable=SC2016,SC2001
#
# Checks scripts/lute-coverage.sh on fixtures, with no Cargo and no Rust build (CI's lint job runs it):
#   - the marker-name rule: a unit-only line's named test is checked, by its full name, against the crate's unit tests
#     where the line is compiled (it has a `DA:` record, even one with no hits) and left out of the black box; it is
#     not checked where the line has no record, or where the marker's `except` list names this system; a valid name
#     passes;
#   - the out-dir rule: a folder that holds files the script did not make is refused, and nothing in it is touched;
#   - `summary` of one crate runs no Cargo: it reads the crate's folder and its unit tests from the gate run's files.
# Each case copies the script into a fixture workspace of its own (a crate `crates/neoc-vm-lute-native/fixture`, where
# the Lute-wide scope reaches it, with one marked line; the reports and lists a gate run would leave) and runs it
# there in `summary` mode (the out-dir case in `both`), with `cargo` off PATH.
#
#   scripts/lute-coverage.check.sh [script]   (default: the lute-coverage.sh beside this file)
#
# Exit status: 0 when every case gives what it should; 1 otherwise, after every case has run.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
script="${1:-$here/lute-coverage.sh}"
case "$(uname -s)" in
  Linux) os=linux ;;
  Darwin) os=macos ;;
  MINGW* | MSYS* | CYGWIN*) os=windows ;;
  *) os=other ;;
esac
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
# a PATH with the tools the script uses and no cargo (so a case that would run Cargo fails, offline or not)
tools="$tmp/bin"
mkdir -p "$tools"
for tool in bash sh env awk sed grep sort find tr uname ls mkdir cat printf tee rm dirname basename wc head mv id chmod ln; do
  found="$(command -v "$tool" || true)"
  [ -n "$found" ] && ln -sf "$found" "$tools/$tool"
done
failures=0

# A fixture workspace for one case, in $root: the script, a crate whose line 3 carries `marker`, the out-dir a gate
# run leaves (its mark, the crate's folder, a list of unit tests holding `tests::the_real_test`) and a black-box report
# whose record for line 3 is `record` (`DA:3,<hits>`, or empty for none).
fixture() {
  local name="$1" marker="$2" record="$3"
  root="$tmp/$name"
  mkdir -p "$root/scripts" "$root/crates/neoc-vm-lute-native/fixture/src" "$root/out/unit-tests"
  cp "$script" "$root/scripts/lute-coverage.sh"
  printf '%s\n' '//! A fixture crate.' 'pub fn checked() -> bool {' "    true $marker" '}' >"$root/crates/neoc-vm-lute-native/fixture/src/lib.rs"
  printf 'made by scripts/lute-coverage.sh, which replaces the files it writes here\nscope: fixture\n' >"$root/out/.lute-coverage"
  printf 'fixture\tcrates/neoc-vm-lute-native/fixture\n' >"$root/out/package.tsv"
  printf '%s\n' 'tests::the_real_test' 'tests::another_test' >"$root/out/unit-tests/crates_neoc-vm-lute-native_fixture.txt"
  {
    echo "SF:$root/crates/neoc-vm-lute-native/fixture/src/lib.rs"
    echo "DA:2,1"
    [ -n "$record" ] && echo "$record"
    echo "DA:4,1"
    echo "end_of_record"
  } >"$root/out/black.lcov"
}

# Runs the fixture's script in `summary` mode for the crate, with cargo off PATH; sets status and output.
summarise() {
  set +e
  output="$(cd "$root" && PATH="$tools" bash scripts/lute-coverage.sh out summary fixture 2>&1)"
  status=$?
  set -e
}

# expect <case> <status> <text the output holds>
expect() {
  if [ "$status" -ne "$2" ] || ! grep -qF -- "$3" <<<"$output"; then
    echo "FAIL  $1: wanted status $2 and \"$3\"; got status $status:"
    sed 's/^/        /' <<<"$output"
    failures=$((failures + 1))
  else
    echo "ok    $1"
  fi
}

fixture valid-name '// coverage-unit-only: a fixture condition. Unit test: `tests::the_real_test`' 'DA:3,0'
summarise
expect "a valid name passes" 0 "unit test: tests::the_real_test"
if grep -qxF "      unit test: tests::the_real_test" <<<"$output"; then
  echo "ok    a valid name is checked, with no note"
else
  echo "FAIL  a valid name was not checked plainly:"
  sed 's/^/        /' <<<"$output"
  failures=$((failures + 1))
fi

fixture stale-name-no-hits '// coverage-unit-only: a fixture condition. Unit test: `tests::a_renamed_test`' 'DA:3,0'
summarise
expect "a stale name fails where the line has a record with no hits" 1 \
  "unit test: tests::a_renamed_test (not a unit test of crates/neoc-vm-lute-native/fixture on $os"

fixture stale-name-no-record '// coverage-unit-only: a fixture condition. Unit test: `tests::a_renamed_test`' ''
summarise
expect "a name is not checked where the line has no record" 0 \
  "unit test: tests::a_renamed_test (not checked here: $os does not compile the line)"

fixture stale-name-except-here "// coverage-unit-only except $os: a fixture condition. Unit test: \`tests::a_renamed_test\`" 'DA:3,1'
summarise
expect "a name is not checked where the marker's except list names this system" 0 \
  "unit test: tests::a_renamed_test (not checked here: the black box reaches the line on $os)"

fixture no-name '// coverage-unit-only: a fixture condition with no test' 'DA:3,0'
summarise
expect "a unit-only line that names no test fails" 1 "unit test: none named"

fixture no-saved-folder '// coverage-unit-only: a fixture condition. Unit test: `tests::the_real_test`' 'DA:3,0'
rm "$root/out/package.tsv"
summarise
expect "summary without the gate run's saved folder fails, and runs no Cargo" 1 "no saved folder for fixture"

# the out-dir rule: a folder holding a file the script did not make is refused, and the file survives (any mode: the
# refusal comes before anything is read or written; `both` is the mode that once deleted `<out>/tests`)
fixture foreign-out-dir '// coverage-unit-only: a fixture condition. Unit test: `tests::the_real_test`' 'DA:3,0'
mkdir -p "$root/caller/tests"
echo keep >"$root/caller/tests/keep.txt"
set +e
output="$(cd "$root" && PATH="$tools" bash scripts/lute-coverage.sh caller both 2>&1)"
status=$?
set -e
expect "a folder the script did not make is refused" 2 "refusing to write into caller"
if [ "$(cat "$root/caller/tests/keep.txt" 2>/dev/null)" = keep ] && [ ! -e "$root/caller/.lute-coverage" ]; then
  echo "ok    the refused folder is left as it was"
else
  echo "FAIL  the refused folder was changed: caller/tests/keep.txt is gone or caller was marked"
  failures=$((failures + 1))
fi

# a folder that cannot be listed cannot be shown to be empty, so it is refused too (root reads it anyway: skipped)
if [ "$(id -u)" != 0 ]; then
  fixture unlisted-out-dir '' 'DA:3,1'
  mkdir -p "$root/hidden"
  echo keep >"$root/hidden/package.tsv"
  chmod 300 "$root/hidden"
  set +e
  output="$(cd "$root" && PATH="$tools" bash scripts/lute-coverage.sh hidden both 2>&1)"
  status=$?
  set -e
  chmod 700 "$root/hidden"
  expect "a folder that cannot be listed is refused" 2 "refusing to write into hidden"
  if [ "$(cat "$root/hidden/package.tsv")" = keep ] && [ ! -e "$root/hidden/.lute-coverage" ]; then
    echo "ok    the unlisted folder is left as it was"
  else
    echo "FAIL  the unlisted folder was changed"
    failures=$((failures + 1))
  fi
fi

# A gate run of one crate, with a stand-in cargo that only answers `pkgid` (every other command fails, so the gate
# itself fails: what is checked is what the run leaves in the out-dir for a later `summary`).
gate_of_fixture() {
  local fake="$tmp/fake-cargo-$1"
  mkdir -p "$fake"
  printf '%s\n' '#!/bin/sh' \
    'if [ "$1" = pkgid ]; then echo "path+file://$PWD/crates/neoc-vm-lute-native/fixture#fixture@0.1.0"; exit 0; fi' \
    'exit 1' >"$fake/cargo"
  chmod +x "$fake/cargo"
  set +e
  output="$(cd "$root" && PATH="$fake:$tools" bash scripts/lute-coverage.sh out white fixture 2>&1)"
  status=$?
  set -e
}

# one out-dir holds one scope's reports: a gate of another crate there is refused, and nothing in it is changed
fixture other-crate '' 'DA:3,1'
printf 'made by scripts/lute-coverage.sh, which replaces the files it writes here\nscope: other\n' >"$root/out/.lute-coverage"
printf 'other\tcrates/neoc-vm-lute-native/other\n' >"$root/out/package.tsv"
gate_of_fixture other-crate
expect "a gate of another crate in an out-dir made for one is refused" 2 "holds the reports of other, not fixture"
if [ "$(cat "$root/out/package.tsv")" = "$(printf 'other\tcrates/neoc-vm-lute-native/other')" ]; then
  echo "ok    the other crate's saved row is left as it was"
else
  echo "FAIL  package.tsv was changed by a refused gate:"
  sed 's/^/        /' "$root/out/package.tsv"
  failures=$((failures + 1))
fi
summarise
expect "summary of a crate in an out-dir made for another is refused" 2 "holds the reports of other, not fixture"

# a mark with no scope line (an out-dir from before the rule, whose reports' scope cannot be shown) is refused
fixture legacy-mark '' 'DA:3,1'
echo "made by scripts/lute-coverage.sh, which replaces the files it writes here" >"$root/out/.lute-coverage"
gate_of_fixture legacy-mark
expect "an out-dir whose mark names no scope is refused" 2 "has no readable scope"

# a mark that cannot be read is not taken for a missing one (root reads it anyway: skipped)
if [ "$(id -u)" != 0 ]; then
  fixture unreadable-mark '' 'DA:3,1'
  chmod 200 "$root/out/.lute-coverage"
  gate_of_fixture unreadable-mark
  chmod 600 "$root/out/.lute-coverage"
  expect "an out-dir whose mark cannot be read is refused" 2 "has no readable scope"
fi

# a gate whose crate folder cannot be saved for summary does not run (root writes anyway: skipped)
if [ "$(id -u)" != 0 ]; then
  fixture unwritable-index '' 'DA:3,1'
  chmod 500 "$root/out"
  gate_of_fixture unwritable-index
  chmod 700 "$root/out"
  expect "a gate that cannot save its crate's folder stops" 2 "could not save fixture's folder"
fi

# a summary claims nothing: on a fresh folder it says no gate ran, and leaves no mark
fixture summary-claims-nothing '' 'DA:3,1'
set +e
output="$(cd "$root" && PATH="$tools" bash scripts/lute-coverage.sh fresh summary 2>&1)"
status=$?
set -e
expect "a summary of a fresh folder says no gate has written there" 1 "no gate run has written into fresh"
if [ ! -e "$root/fresh/.lute-coverage" ]; then
  echo "ok    the summary left no mark"
else
  echo "FAIL  a summary claimed a fresh folder"
  failures=$((failures + 1))
fi

# a valid gate claims a fresh folder, and a later run of its scope accepts the mark it wrote
fixture first-claim '' 'DA:3,1'
gate_of_fixture first-claim-fake
set +e
output="$(cd "$root" && PATH="$tmp/fake-cargo-first-claim-fake:$tools" bash scripts/lute-coverage.sh fresh white fixture 2>&1)"
set -e
if grep -qx 'scope: fixture' "$root/fresh/.lute-coverage" 2>/dev/null &&
  grep -qxF "$(printf 'fixture\tcrates/neoc-vm-lute-native/fixture')" "$root/fresh/package.tsv" 2>/dev/null; then
  echo "ok    a valid gate claims a fresh folder for its scope and saves its folder"
else
  echo "FAIL  a valid gate did not claim a fresh folder:"
  sed 's/^/        /' <<<"$output"
  failures=$((failures + 1))
fi
set +e
output="$(cd "$root" && PATH="$tools" bash scripts/lute-coverage.sh fresh summary fixture 2>&1)"
set -e
if ! grep -qE "holds the reports of|no readable scope|no gate run has written" <<<"$output"; then
  echo "ok    a later run of the same scope accepts the mark the gate wrote"
else
  echo "FAIL  the gate's own mark was refused:"
  sed 's/^/        /' <<<"$output"
  failures=$((failures + 1))
fi

# a registry dependency is not a workspace member: it claims nothing
fixture registry-package '' 'DA:3,1'
mkdir -p "$tmp/fake-cargo-registry"
printf '%s\n' '#!/bin/sh' 'echo "registry+https://github.com/rust-lang/crates.io-index#serde@1.0.0"' >"$tmp/fake-cargo-registry/cargo"
chmod +x "$tmp/fake-cargo-registry/cargo"
set +e
output="$(cd "$root" && PATH="$tmp/fake-cargo-registry:$tools" bash scripts/lute-coverage.sh fresh white serde 2>&1)"
status=$?
set -e
expect "a registry dependency's gate stops" 2 "no package serde in this workspace"
if [ ! -e "$root/fresh/.lute-coverage" ]; then
  echo "ok    the registry package left no mark"
else
  echo "FAIL  a registry package claimed a folder"
  failures=$((failures + 1))
fi

# a folder where package.tsv should be stops the gate (the index would be moved into it)
fixture index-is-a-folder '' 'DA:3,1'
rm "$root/out/package.tsv"
mkdir "$root/out/package.tsv"
gate_of_fixture index-is-a-folder
expect "a gate whose package.tsv is a folder stops" 2 "could not save fixture's folder"

# a mistyped package claims nothing: cargo knows no such package, and no mark is made
fixture unknown-package '' 'DA:3,1'
mkdir -p "$tmp/fake-cargo-none"
printf '%s\n' '#!/bin/sh' 'exit 101' >"$tmp/fake-cargo-none/cargo"
chmod +x "$tmp/fake-cargo-none/cargo"
set +e
output="$(cd "$root" && PATH="$tmp/fake-cargo-none:$tools" bash scripts/lute-coverage.sh fresh white no-such-crate 2>&1)"
status=$?
set -e
expect "a gate of a package cargo does not know stops" 2 "no package no-such-crate"
if [ ! -e "$root/fresh/.lute-coverage" ]; then
  echo "ok    the mistyped gate left no mark"
else
  echo "FAIL  a mistyped package claimed a folder"
  failures=$((failures + 1))
fi

# a crate whose markers no longer name a test keeps no list from an earlier run for `summary` to accept names from
fixture stale-list '' 'DA:3,1'
gate_of_fixture stale-list
if [ ! -e "$root/out/unit-tests/crates_neoc-vm-lute-native_fixture.txt" ]; then
  echo "ok    a gate run drops the old list of a scoped crate that names no test now"
else
  echo "FAIL  a gate run left the old unit-test list of a crate with no unit-only marker"
  failures=$((failures + 1))
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures case(s) failed"
  exit 1
fi
echo "every case passed"
