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
#   `// coverage-unit-only: <reason>` the black box only: what the built binary cannot be made to meet from outside (an
#                                      OS call that fails), which a unit test reaches through a seam and must assert.
# A marker at the end of a line marks that line; on lines of its own (the reason may run on over further comment lines)
# it marks the first code line after it. Each marked line is listed with its reason. Each gate writes its lcov and its
# table under the out-dir.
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

# The markers that take a line out of each gate's count.
markers() {
  if [ "$1" = black ]; then echo '// coverage-(excluded|unit-only):'; else echo '// coverage-excluded:'; fi
}

# Prints "file lines missed percent" for the scoped files of an lcov file (the gate, white or black, says which marked
# lines are not counted), then each file's missed lines.
summarize() {
  awk -v scope="$scope" -v marker="$(markers "$2")" '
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
          if (line ~ marker) {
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

# Lists each marked line in the scoped source, with the gates it is left out of and its reason, so the report shows
# what is not counted.
exclusions() {
  find crates -path '*/src/*.rs' ! -name '*_tests.rs' 2>/dev/null | grep -E "$scope" | sort | while read -r file; do
    awk -v file="$file" '
      /\/\/ coverage-(excluded|unit-only):/ {
        kind = ($0 ~ /\/\/ coverage-excluded:/) ? "excluded (both gates)" : "unit-only (black box)"
        reason = $0; sub(/^.*\/\/ coverage-(excluded|unit-only): */, "", reason)
        if ($0 ~ /^[ \t]*\/\//) { pending = reason; pkind = kind; next }
        print "  " kind " " file ":" NR ": " reason; next
      }
      pending != "" && /^[ \t]*\/\// { r = $0; sub(/^[ \t]*\/\/ */, "", r); pending = pending " " r; next }
      pending != "" && !/^[ \t]*$/ { print "  " pkind " " file ":" NR ": " pending; pending = "" }
    ' "$file"
  done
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
  echo "==> lines not counted (coverage-excluded: neither gate; coverage-unit-only: the black box), with their reasons"
  exclusions
fi
echo "reports kept in $out; delete $base/llvm-cov-target when done"
exit "$failed"
