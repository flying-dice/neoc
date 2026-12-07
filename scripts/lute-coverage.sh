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
# The reason names the system condition, and a unit-only reason names its unit test: "Unit test: `<path::to::test>`"
# (the run fails when the named test is not in the crate's source).
# A marker at the end of a line marks that line; on lines of its own (the reason may run on over further comment lines)
# it marks the first code line after it. Each marked line is listed with its reason and test, and each crate's markers
# are counted (`excluded`, `unit-only` on this system, `black-box-here`: unit-only elsewhere, counted here) in a table
# and in <out-dir>/markers.tsv, one line per crate, to sum across crates. Each gate writes its lcov and its table under
# the out-dir.
#
#   scripts/lute-coverage.sh [out-dir] [white|black|both|summary] [package]
#
# Default out-dir target/lute-coverage; with no second argument (or `both`) both gates run (a cold build takes a long
# while). `summary` only prints the tables of the lcov files an earlier run left.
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
mkdir -p "$out"
# where the instrumented builds go: llvm-cov-target under the target folder, as cargo-llvm-cov puts them (a relative
# CARGO_TARGET_DIR is cargo's relative to here, the workspace root; made absolute, as the feature runner starts neoc
# from each scenario's own folder)
base="${CARGO_TARGET_DIR:-target}"
case "$base" in
  /*) ;;
  *) base="$PWD/$base" ;;
esac

if [ -n "$package" ]; then
  # the crate's folder, from cargo's id for it: path+file:///<dir>#<name>@<version>
  id="$(cargo pkgid -p "$package")"
  dir="${id#path+file://}"
  dir="${dir%%#*}"
  crate="${dir#"$PWD"/}"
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

# Lists each marked line with its kind, reason and unit test (a unit-only line whose test is not named, or not in its
# crate's source, fails the run), then counts each crate's markers into $out/markers.tsv (crate, excluded, unit-only,
# black-box-here), one line per crate, so that the counts of several crates' runs add up.
report_markers() {
  local rows label
  rows="$(marker_rows)"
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
    elif grep -rqE "fn ${test##*::}\(" "$crate/src"; then
      echo "      unit test: $test"
    else
      echo "      unit test: $test (no such test in $crate/src)"
      failed=1
    fi
  done <<<"$rows"
  printf 'crate\texcluded\tunit-only\tblack-box-here\n' >"$out/markers.tsv"
  if [ -n "$rows" ]; then
    awk -F'\t' '{ crates[$1]; count[$1, $3]++ }
      END { for (c in crates) printf "%s\t%d\t%d\t%d\n", c, count[c, "excluded"], count[c, "unit-only"], count[c, "black-box-here"] }' \
      <<<"$rows" | sort >>"$out/markers.tsv"
  fi
  echo "==> markers by crate on $os (also in $out/markers.tsv)"
  awk -F'\t' 'NR == 1 { printf "%-48s %9s %10s %15s\n", $1, $2, $3, $4; next }
    { printf "%-48s %9d %10d %15d\n", $1, $2, $3, $4; e += $2; u += $3; h += $4 }
    END { printf "%-48s %9d %10d %15d\n", "total", e, u, h }' "$out/markers.tsv"
}

# A gate that fails (a test or a scoreboard file) or misses lines makes the run exit 1, once every report is written.
failed=0
gates=()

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
echo "reports kept in $out; delete $base/llvm-cov-target when done"
exit "$failed"
