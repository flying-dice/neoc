#!/usr/bin/env bash
# Line coverage of the Lute compatibility code against fd-build's two gates (each 100% of lines):
#   white box: the unit tests beside the code (cargo test of the scoped crates);
#   black box: the built `neoc` through the real host, driven by the Lute scoreboard (scripts/lute-tests.luau) and the
#              cucumber features (cargo test -p neoc --test features, which takes the binary from $NEOC, and runs
#              neoc's own features/ and the features/ folder of each runtime crate).
# Prints, for each, the per-file line coverage of the scoped source only and the lines that are missed. Not counted:
# unit-test files (`*_tests.rs`), a file's inline test module (the `mod` that follows its top-level `#[cfg(test)]`),
# and each marked line, by gate:
#   `// coverage-excluded: <reason>`  neither gate: what no test can reach (a platform's branch, an abort);
#   `// coverage-unit-only: <reason>` the black box only: what the built binary cannot be put in from outside (an OS
#                                      call that fails), which a unit test reaches through a seam and must assert;
#   `// coverage-unit-only except <os>[, <os>]: <reason>`  the same, but on the systems named (linux, macos, windows)
#                                      the black box reaches the line (a container's seccomp filter or user id) and it
#                                      counts there.
# The reason names the system condition, and a unit-only reason names its unit test by its full name: "Unit test:
# `<path::to::test>`" (the run fails unless `cargo test -p <package> --lib -- --list` lists exactly that name, on a
# system that compiles the line and leaves it out of the black box; elsewhere the name is listed as not checked here).
# The list is written by a gate run and kept under <out-dir>/unit-tests, so `summary` builds nothing.
# A marker at the end of a line marks that line; on lines of its own (the reason may run on over further comment lines)
# it marks the first code line after it. Each marked line is listed with its reason and test, and each crate's markers
# are counted for each system (`excluded`; `unit-only`: out of the black box there; `black-box`: unit-only elsewhere,
# counted there) in a table and in <out-dir>/markers.tsv, one line per crate and system, to sum across crates. After a
# black-box run, each line whose `except` marker names this system must be hit in its black box, or the run fails (a
# marker that names only other systems is listed as not checked: no CI lane produces black-box coverage yet, so it is
# checked where a reviewer runs the gate, in a Linux container for `except linux`). Each gate writes its lcov and its
# table under the out-dir.
#
#   scripts/lute-coverage.sh [out-dir] [white|black|both|summary] [package]
#
# Default out-dir target/lute-coverage; with no second argument (or `both`) both gates run (a cold build takes a long
# while). `summary` only prints the tables of the lcov files an earlier run left, and runs no Cargo: the crate's folder
# and its unit tests come from what the gate run saved beside them.
# The out-dir is the script's own: it must be new or empty, and the script marks it (`.lute-coverage`) and from then on
# replaces only the files it writes there. A folder that holds anything else, and no mark, is refused (exit 2), so a
# mistyped out-dir (`crates/neoc`) loses nothing.
# With a package (`neoc-vm-lute-process`), one crate's gates, scoped to its src/: white box is its unit tests alone
# (`cargo llvm-cov -p <package> --lib`); black box is the instrumented neoc driven by that crate's own features/ only
# (no scoreboard, none of the other features), so each crate's stories are seen to reach each of its lines.
# Exit status: 0 when every gate run (or, for `summary`, every table printed) covers every line and none of its tests or
# scoreboard files failed; 1 otherwise, after the reports are written (a report that holds no line of the scope fails
# too: it measured something else). Needs cargo-llvm-cov and llvm-tools (the pinned
# Lute that runs the scoreboard is fetched by scripts/lute.sh):
#   cargo install cargo-llvm-cov --locked && rustup component add llvm-tools-preview
# The instrumented build lives in llvm-cov-target under the target folder ($CARGO_TARGET_DIR, else target/; several
# GB): delete it when done.
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-target/lute-coverage}"
only="${2:-both}"
package="${3:-}"
case "$only" in
  both | white | black | summary) ;;
  *)
    echo "usage: scripts/lute-coverage.sh [out-dir] [white|black|both|summary] [package]  (unknown mode '$only')" >&2
    exit 2
    ;;
esac
# The out-dir is the script's own (see above), and holds one scope's reports: a crate's, or the Lute-wide run's
# ("lute"). Its reports have shared names (white.lcov, black.lcov), so the scope is written into the mark when a gate
# run claims the folder (after its package is known to exist: a mistyped name claims nothing), and a run of another
# scope there, `summary` included, is refused before anything is read or written. `summary` claims nothing. A folder
# must be new or empty to be claimed (one that cannot be listed is refused: its emptiness cannot be shown); a mark
# with no scope line, from before this rule, is refused (give a new folder). Runs that share an out-dir are not
# supported at the same time (they share its lists and reports): run one gate after another.
want="${package:-lute}"
mark="$out/.lute-coverage"
if [ -n "$package" ] && [ "$only" != summary ]; then
  # the crate's folder, from cargo's id for it: path+file:///<dir>#<name>@<version>, saved for `summary`
  # a workspace member's id is a path below here (a registry dependency's is not, and has no source to measure)
  if ! id="$(cargo pkgid -p "$package")" || [ "${id#path+file://"$PWD"/}" = "$id" ]; then
    echo "lute-coverage.sh: no package $package in this workspace" >&2
    exit 2
  fi
  dir="${id#path+file://}"
  dir="${dir%%#*}"
  crate="${dir#"$PWD"/}"
fi
if [ ! -e "$mark" ] && [ ! -L "$mark" ]; then
  if [ "$only" = summary ]; then
    echo "lute-coverage.sh: no gate run has written into $out (it has no .lute-coverage mark): run a gate first" >&2
    exit 1
  fi
  if [ -e "$out" ] && { ! listing="$(ls -A "$out" 2>/dev/null)" || [ -n "$listing" ]; }; then
    echo "lute-coverage.sh: refusing to write into $out: it holds files this script did not make (it has no" >&2
    echo ".lute-coverage mark); give a new or empty folder" >&2
    exit 2
  fi
  mkdir -p "$out"
  if ! (
    set -C
    printf 'made by scripts/lute-coverage.sh, which replaces the files it writes here\nscope: %s\n' "$want" >"$mark"
  ) 2>/dev/null && [ ! -e "$mark" ]; then
    echo "lute-coverage.sh: could not write the mark $mark" >&2
    exit 2
  fi
fi
if [ ! -f "$mark" ] || ! had="$(sed -n 's/^scope: //p' "$mark" 2>/dev/null)" || [ -z "$had" ]; then
  echo "lute-coverage.sh: $out has no readable scope in its .lute-coverage mark (made before one out-dir held one" >&2
  echo "scope?); give a new or empty folder" >&2
  exit 2
fi
if [ "$had" != "$want" ]; then
  echo "lute-coverage.sh: $out holds the reports of $had, not $want: give each scope its own out-dir" >&2
  exit 2
fi
# where the instrumented builds go: llvm-cov-target under the target folder, as cargo-llvm-cov puts them (a relative
# CARGO_TARGET_DIR is cargo's relative to here, the workspace root; made absolute, as the feature runner starts neoc
# from each scenario's own folder)
base="${CARGO_TARGET_DIR:-target}"
case "$base" in
  /*) ;;
  *) base="$PWD/$base" ;;
esac

# package.tsv: the crate's folder, as a gate run found it, for `summary` (which runs no Cargo)
if [ -n "$package" ] && [ "$only" = summary ]; then
  crate="$(awk -F'\t' -v p="$package" '$1 == p { print $2 }' "$out/package.tsv" 2>/dev/null || true)"
  if [ -z "$crate" ]; then
    echo "no saved folder for $package in $out/package.tsv: run a gate for it first" >&2
    exit 1
  fi
  scope="${crate}/src/"
  packages=("$package")
elif [ -n "$package" ]; then
  if [ -d "$out/package.tsv" ] || ! printf '%s\t%s\n' "$package" "$crate" >"$out/package.tsv.$$" ||
    ! mv "$out/package.tsv.$$" "$out/package.tsv"; then
    echo "lute-coverage.sh: could not save $package's folder in $out/package.tsv; no gate is run" >&2
    exit 2
  fi
  scope="${crate}/src/"
  packages=("$package")
else
  # The Lute work's own source: the require resolver and Lute host in core, the lute crate, every native crate.
  scope='crates/neoc-vm-core/src/(luau_require|lute)\.rs|crates/neoc-vm-lute/src/lib\.rs|crates/neoc-vm-lute-native/[a-z]+/src/'
  packages=(neoc-vm-core neoc-vm-lute neoc-vm-lute-crypto neoc-vm-lute-fs neoc-vm-lute-io neoc-vm-lute-luau neoc-vm-lute-net neoc-vm-lute-process neoc-vm-lute-system neoc-vm-lute-task neoc-vm-lute-time neoc-vm-lute-vm)
fi

# This system, as a marker's `except` list names it.
case "$(uname -s)" in
  Linux) os=linux ;;
  Darwin) os=macos ;;
  MINGW* | MSYS* | CYGWIN*) os=windows ;;
  *) os=other ;;
esac

# What a marker on a line makes of it on this system ($os): "" (no marker), "excluded" (neither gate), "unit-only" (out
# of the black box here) or "black-box-here" (an `except` marker that names this system: counted in both gates here);
# marker_on is the `except` list; marker_reason is the reason, after the marker.
AWK_MARKER='
function marker_kind(line,   text) {
  marker_on = ""
  if (line !~ /\/\/ coverage-(excluded|unit-only( except [a-z, ]+)?):/) return ""
  text = line; sub(/^.*\/\/ coverage-/, "", text)
  if (text ~ /^excluded:/) return "excluded"
  if (text ~ /^unit-only:/) return "unit-only"
  marker_on = text; sub(/^unit-only except /, "", marker_on); sub(/:.*$/, "", marker_on); gsub(/ /, "", marker_on)
  return (("," marker_on ",") ~ ("," os ",")) ? "black-box-here" : "unit-only"
}
function marker_reason(line,   text) {
  text = line; sub(/^.*\/\/ coverage-(excluded|unit-only( except [a-z, ]+)?): */, "", text); return text
}
'

# Prints "file lines missed percent" for the scoped files of an lcov file (the gate, white or black, says which marked
# lines are not counted), then each file's missed lines.
summarize() {
  awk -v scope="$scope" -v gate="$2" -v os="$os" "$AWK_MARKER"'
    /^SF:/ {
      path = substr($0, 4); file = path; sub(/^.*\/crates\//, "crates/", file)
      keep = (file ~ scope) && (file !~ /_tests\.rs$/)
      cutoff = 1000000000
      split("", excluded)
      if (keep) {
        # the inline test module starts at the top-level `#[cfg(test)]` (and any attributes after it) right before a
        # `mod {`; a `mod name;` there is a test file of its own, not counted (above)
        n = 0; at = 0; pending = 0
        while ((getline line < path) > 0) {
          n++
          kind = marker_kind(line)
          if (kind == "excluded" || (gate == "black" && kind == "unit-only")) {
            if (line ~ /^[ \t]*\/\//) { pending = 1 } else { excluded[n] = 1 }
          } else if (pending && line !~ /^[ \t]*\/\// && line !~ /^[ \t]*$/) {
            excluded[n] = 1; pending = 0
          }
          if (cutoff < 1000000000) continue
          if (line ~ /^#\[cfg\(test\)\]/) { if (!at) at = n; continue }
          if (at && line ~ /^#\[/) continue
          if (at && line ~ /^(pub(\([a-z]+\))? )?mod [A-Za-z_][A-Za-z0-9_]* *\{/) { cutoff = at; continue }
          at = 0
        }
        close(path)
      }
    }
    keep && /^DA:/ {
      split(substr($0, 4), a, ",")
      if (a[1] + 0 >= cutoff || (a[1] in excluded)) next
      if (a[2] == 0) { missed[file]++; miss[file] = miss[file] " " a[1] }
      lines[file]++
    }
    END {
      for (f in lines) printf "%-62s %5d %5d %7.2f%%\n", f, lines[f], missed[f] + 0, 100 * (lines[f] - missed[f]) / lines[f] | "sort"
      close("sort")
      for (f in lines) if (missed[f]) print "  missed " f ":" miss[f]
    }' "$1"
}

# Each marked line of the scoped source, one per line, tab-separated: its crate (the folder above `src/`), file:line,
# kind on this system (marker_kind), the systems whose black box reaches it (an `except` list), its reason, and the unit
# test the reason names ("Unit test: `<path>`"; the reason is given without it).
marker_rows() {
  find crates -path '*/src/*.rs' ! -name '*_tests.rs' 2>/dev/null | grep -E "$scope" | sort | while read -r file; do
    awk -v file="$file" -v os="$os" "$AWK_MARKER"'
      function row(n, kind, on, reason,   test, crate) {
        test = ""
        if (match(reason, /[Uu]nit test: *`[^`]+`/)) {
          test = substr(reason, RSTART, RLENGTH); sub(/^[Uu]nit test: *`/, "", test); sub(/`$/, "", test)
          reason = substr(reason, 1, RSTART - 1) substr(reason, RSTART + RLENGTH)
        }
        sub(/[ .]+$/, "", reason)
        crate = file; sub(/\/src\/.*$/, "", crate)
        # "-" for an empty field, as the shell reads tab-separated fields (consecutive tabs would be one)
        printf "%s\t%s:%d\t%s\t%s\t%s\t%s\n", crate, file, n, kind, (on == "" ? "-" : on), reason, (test == "" ? "-" : test)
      }
      {
        kind = marker_kind($0)
        if (kind != "") {
          if ($0 ~ /^[ \t]*\/\//) { pending = marker_reason($0); pkind = kind; pon = marker_on; next }
          row(NR, kind, marker_on, marker_reason($0)); next
        }
      }
      pending != "" && /^[ \t]*\/\// { r = $0; sub(/^[ \t]*\/\/ */, "", r); pending = pending " " r; next }
      pending != "" && !/^[ \t]*$/ { row(NR, pkind, pon, pending); pending = "" }
    ' "$file"
  done
}

# The file that holds a crate's unit tests, by their full names (`spawn::tests::name`), one per line: the inventory the
# markers' named tests are checked against.
inventory_of() {
  echo "$out/unit-tests/$(echo "$1" | tr / _).txt"
}

# Lists each crate's unit tests, as the test harness names them (`cargo test -p <package> --lib -- --list`), into its
# inventory_of file, for every crate whose markers name a test. Run before the gates, in the caller's own build (not
# the instrumented one, whose variables the black box exports), and kept beside the reports: `summary` reads them and
# builds nothing.
list_unit_tests() {
  local crate package
  mkdir -p "$out/unit-tests"
  # every scoped crate's old list goes first, so a crate whose markers no longer name a test keeps no stale list
  # for a later `summary` to accept names from
  while read -r crate; do
    rm -f "$(inventory_of "$crate")"
  done < <(find crates -path '*/src/*.rs' 2>/dev/null | grep -E "$scope" | sed 's#/src/.*##' | sort -u)
  while read -r crate; do
    [ -n "$crate" ] || continue
    package="$(awk -F'"' '/^\[package\]/ { p = 1; next } /^\[/ { p = 0 } p && /^name *=/ { print $2; exit }' "$crate/Cargo.toml")"
    echo "==> unit tests of $package (the tests markers may name)"
    if ! cargo test -q -p "$package" --lib -- --list 2>/dev/null | sed -n 's/: test$//p' >"$(inventory_of "$crate")"; then
      echo "(the unit tests of $package could not be listed)"
      failed=1
    fi
  done < <(awk -F'\t' '$3 != "excluded" { print $1 }' <<<"$markers" | sort -u)
}

# The lines this system compiles: each file:line with a line record in this run's reports (the gates run, or the
# reports `summary` reads), one per line, in $out/compiled.txt.
compiled_lines() {
  local gate reports=()
  for gate in ${gates[@]+"${gates[@]}"}; do [ -s "$out/$gate.lcov" ] && reports+=("$out/$gate.lcov"); done
  : >"$out/compiled.txt"
  [ "${#reports[@]}" -gt 0 ] || return 0
  awk -F, '/^SF:/ { file = substr($0, 4); sub(/^.*\/crates\//, "crates/", file) }
    /^DA:/ { print file ":" substr($1, 4) }' "${reports[@]}" | sort -u >"$out/compiled.txt"
}

# Lists each marked line with its kind, reason and unit test, then counts each crate's markers, for each system, into
# $out/markers.tsv (crate, os, excluded, unit-only: out of the black box there, black-box: unit-only elsewhere and in the
# black box there), one line per crate and system, so that the counts of several crates' runs add up.
# A unit-only line must name its unit test, and the name is checked, by its full name, against the crate's unit tests
# on a system that needs the test: one that compiles the line (it has a line record in this run's reports) and leaves
# it out of the black box (no `except` for this system). There the test must reach the line, so it must be compiled
# there too, and a stale name fails. Elsewhere the name is listed as not checked here: the line is not compiled here (a
# `cfg` for another system, whose tests are not compiled here either), or the black box reaches it here.
report_markers() {
  local label
  compiled_lines
  echo "==> lines not counted on $os, with their reasons (excluded: neither gate; unit-only: the black box;"
  echo "    black-box-here: an \`except $os\` marker, unit-only elsewhere and counted in both gates here)"
  while IFS=$'\t' read -r crate at kind on reason test; do
    [ -n "$crate" ] || continue
    label="$kind"
    [ "$on" != - ] && label="$kind (black box on $on)"
    echo "  $label $at: $reason"
    [ "$kind" = excluded ] && continue
    if [ "$test" = - ]; then
      echo "      unit test: none named"
      failed=1
    elif [ "$kind" = black-box-here ]; then
      echo "      unit test: $test (not checked here: the black box reaches the line on $os)"
    elif ! grep -qxF "$at" "$out/compiled.txt"; then
      echo "      unit test: $test (not checked here: $os does not compile the line)"
    elif [ ! -f "$(inventory_of "$crate")" ]; then
      echo "      unit test: $test (not checked: no list of $crate's unit tests in $out/unit-tests; a gate run writes it)"
      failed=1
    elif grep -qxF "$test" "$(inventory_of "$crate")"; then
      echo "      unit test: $test"
    else
      echo "      unit test: $test (not a unit test of $crate on $os: cargo test --lib -- --list names no such test)"
      failed=1
    fi
  done <<<"$markers"
  printf 'crate\tos\texcluded\tunit-only\tblack-box\n' >"$out/markers.tsv"
  if [ -n "$markers" ]; then
    awk -F'\t' 'BEGIN { split("linux macos windows", systems, " ") }
      { crates[$1]
        for (i in systems) {
          s = systems[i]
          if ($3 == "excluded") excluded[$1, s]++
          else if (("," $4 ",") ~ ("," s ",")) black[$1, s]++
          else unit[$1, s]++
        } }
      END { for (c in crates) for (i in systems) { s = systems[i]
        printf "%s\t%s\t%d\t%d\t%d\n", c, s, excluded[c, s], unit[c, s], black[c, s] } }' \
      <<<"$markers" | sort >>"$out/markers.tsv"
  fi
  echo "==> markers by crate and system (also in $out/markers.tsv; unit-only: out of the black box on that system;"
  echo "    black-box: an \`except\` marker that names it, in both gates there)"
  awk -F'\t' 'NR == 1 { printf "%-44s %-8s %9s %10s %10s\n", $1, $2, $3, $4, $5; next }
    { printf "%-44s %-8s %9d %10d %10d\n", $1, $2, $3, $4, $5; e[$2] += $3; u[$2] += $4; b[$2] += $5 }
    END { n = split("linux macos windows", s, " ")
      for (i = 1; i <= n; i++) printf "%-44s %-8s %9d %10d %10d\n", "total", s[i], e[s[i]], u[s[i]], b[s[i]] }' \
    "$out/markers.tsv"
}

# The `except` check: each line whose marker names this system must be hit in this system's black box. The black-box
# gate counts those lines already; this names each one and fails on a marker that names a line the black box here does
# not reach, or one with no code on it (an empty or closing line, which no gate would count). A marker that names
# another system is listed as not checked here: only that system's black box can check it.
check_except_markers() {
  local lcov="$out/black.lcov" rows elsewhere
  rows="$(awk -F'\t' '$3 == "black-box-here"' <<<"$markers")"
  elsewhere="$(awk -F'\t' '$4 != "-" && $3 != "black-box-here"' <<<"$markers" | grep -c . || true)"
  echo "==> \`except $os\` markers: each line must be hit in the $os black box"
  if [ -z "$rows" ]; then
    echo "  none name $os"
  elif [ ! -s "$lcov" ]; then
    echo "  not checked: no black-box report at $lcov (run the black gate)"
  else
    if ! awk -F'\t' '
      FNR == NR {
        if ($0 ~ /^SF:/) { file = substr($0, 4); sub(/^.*\/crates\//, "crates/", file) }
        else if ($0 ~ /^DA:/) { split(substr($0, 4), a, ","); key = file ":" a[1]; seen[key] = 1; if (a[2] + 0 > hits[key] + 0) hits[key] = a[2] + 0 }
        next
      }
      {
        if (!($2 in seen)) { printf "  NOT CHECKED %s: no code on the marked line (move the marker onto the line it excuses)\n", $2; bad = 1 }
        else if (hits[$2] == 0) { printf "  NOT HIT %s: the %s black box does not reach it (drop %s from the marker, or add the scenario)\n", $2, os, os; bad = 1 }
        else printf "  hit %s (%d times)\n", $2, hits[$2]
      }
      END { exit bad }' os="$os" "$lcov" - <<<"$rows"; then
      failed=1
    fi
  fi
  if [ "$elsewhere" -gt 0 ]; then
    echo "  not checked here: $elsewhere marked lines name only other systems; their black box checks them (no CI lane"
    echo "  produces black-box coverage yet: a reviewer runs the gate there, a Linux container for \`except linux\`)"
  fi
}

# A gate that fails (a test or a scoreboard file) or misses lines makes the run exit 1, once every report is written.
failed=0
gates=()
# the markers, read once (the source does not change during the run), and the unit tests they may name
markers="$(marker_rows)"
if [ "$only" != summary ]; then
  # each crate's list replaced file by file (a list that cannot be written again is left empty, and its names fail)
  list_unit_tests
fi

if [ "$only" = both ] || [ "$only" = white ]; then
  echo "==> white box: unit tests of the scoped crates"
  gates+=(white)
  rm -f "$out/white.lcov"
  cargo llvm-cov clean --workspace
  args=()
  for p in "${packages[@]}"; do args+=(-p "$p"); done
  # one crate's gate is its unit tests alone; the Lute-wide gate keeps every test of the scoped crates
  if [ -n "$package" ]; then args+=(--lib); fi
  if ! cargo llvm-cov --no-report --no-fail-fast "${args[@]}"; then
    echo "(some unit tests failed; coverage is still collected)"
    failed=1
  fi
  cargo llvm-cov report --lcov --output-path "$out/white.lcov" >/dev/null
fi

if [ "$only" = both ] || [ "$only" = black ]; then
  if [ -n "$package" ]; then
    echo "==> black box: instrumented neoc, driven by $crate/features"
    [ -d "$crate/features" ] || { echo "$crate has no features/ folder" >&2; exit 1; }
  else
    echo "==> black box: instrumented neoc, the Lute scoreboard and the features"
  fi
  gates+=(black)
  rm -f "$out/black.lcov"
  # the workspace's own objects too: a unit-test binary the white box left would count its lines here, unrun
  cargo llvm-cov clean --workspace
  target="$base/llvm-cov-target"
  export CARGO_LLVM_COV_TARGET_DIR="$target" CARGO_LLVM_COV_BUILD_DIR="$target"
  eval "$(cargo llvm-cov show-env --sh)"
  export CARGO_TARGET_DIR="$target"
  cargo build -p neoc
  neoc="$target/debug/neoc"
  if [ -n "$package" ]; then
    # the crate's features alone (an absolute --input replaces the folders the runner finds), and the suite alone
    # (`--child-run-only`: not the runner's self-checks, which run scenarios of neoc's own)
    if ! NEOC="$neoc" cargo test -p neoc --test features -- --child-run-only --input "$PWD/$crate/features/*.feature"; then
      echo "(some features failed; coverage is still collected)"
      failed=1
    fi
  else
    if ! scripts/lute.sh run scripts/lute-tests.luau --neoc "$neoc"; then
      echo "(scoreboard reported failures; coverage is still collected)"
      failed=1
    fi
    if ! NEOC="$neoc" cargo test -p neoc --test features; then
      echo "(some features failed; coverage is still collected)"
      failed=1
    fi
  fi
  # every instrumented process wrote a profile; the report merges them (in a shell without the build's variables)
  env -u CARGO_LLVM_COV -u CARGO_LLVM_COV_SHOW_ENV -u CARGO_LLVM_COV_TARGET_DIR -u CARGO_LLVM_COV_BUILD_DIR \
    -u RUSTC_WRAPPER CARGO_TARGET_DIR="$base" cargo llvm-cov report --lcov --output-path "$out/black.lcov" >/dev/null
fi

if [ "$only" = summary ]; then
  for gate in white black; do [ -f "$out/$gate.lcov" ] && gates+=("$gate"); done
  if [ "${#gates[@]}" -eq 0 ]; then
    echo "no coverage report to summarise: neither $out/white.lcov nor $out/black.lcov exists (run a gate first)" >&2
    exit 1
  fi
fi
for gate in ${gates[@]+"${gates[@]}"}; do
  if [ ! -f "$out/$gate.lcov" ]; then
    echo "==> $gate box: no report at $out/$gate.lcov"
    failed=1
    continue
  fi
  echo "==> $gate box: line coverage of ${crate:-the Lute source}"
  echo "file  lines  missed  line%"
  summarize "$out/$gate.lcov" "$gate" | tee "$out/$gate.txt"
  if [ ! -s "$out/$gate.txt" ]; then
    echo "(the $gate box report holds no line of ${crate:-the Lute source}: it measured something else)"
    failed=1
  elif grep -q '^  missed ' "$out/$gate.txt"; then
    echo "(the $gate box gate misses lines)"
    failed=1
  fi
done
if [ "${#gates[@]}" -gt 0 ]; then
  report_markers
fi
case " ${gates[*]-} " in
  *" black "*) check_except_markers ;;
esac
echo "reports kept in $out; delete $base/llvm-cov-target when done"
exit "$failed"
