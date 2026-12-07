#!/usr/bin/env bash
# Line coverage of the Lute compatibility code against fd-build's two gates (each 100% of lines):
#   white box: the unit tests beside the code (cargo test of the scoped crates);
#   black box: the built `neoc` through the real host, driven by the Lute scoreboard (scripts/lute-tests.luau) and the
#              cucumber features (cargo test -p neoc --test features, which takes the binary from $NEOC).
# Prints, for each, the per-file line coverage of the scoped source only (a file's test module, the `mod` that follows
# its top-level `#[cfg(test)]`, is not counted; other `#[cfg(test)]` items are) and the lines that are missed. Each gate
# writes its lcov and its table under the out-dir.
#
#   scripts/lute-coverage.sh [out-dir] [white|black|summary]
#
# Default out-dir target/lute-coverage; with no second argument both gates run (a cold build takes a long while).
# `summary` only prints the tables of the lcov files an earlier run left.
# Exit status: 0 when every gate run (or, for `summary`, every table printed) covers every line and none of its tests or
# scoreboard files failed; 1 otherwise, after the reports are written. Needs cargo-llvm-cov and llvm-tools (the pinned
# Lute that runs the scoreboard is fetched by scripts/lute.sh):
#   cargo install cargo-llvm-cov --locked && rustup component add llvm-tools-preview
# The instrumented build lives in target/llvm-cov-target (several GB): delete it when done.
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-target/lute-coverage}"
only="${2:-both}"
case "$only" in
  both | white | black | summary) ;;
  *)
    echo "usage: scripts/lute-coverage.sh [out-dir] [white|black|summary]  (unknown mode '$only')" >&2
    exit 2
    ;;
esac
mkdir -p "$out"

# The Lute work's own source: the require resolver and Lute host in core, the lute crate, every native crate.
scope='crates/neoc-vm-core/src/(luau_require|lute)\.rs|crates/neoc-vm-lute/src/lib\.rs|crates/neoc-vm-lute-native/[a-z]+/src/'
packages=(neoc-vm-core neoc-vm-lute neoc-vm-lute-crypto neoc-vm-lute-fs neoc-vm-lute-io neoc-vm-lute-luau neoc-vm-lute-net neoc-vm-lute-process neoc-vm-lute-system neoc-vm-lute-task neoc-vm-lute-time neoc-vm-lute-vm)

# Prints "file lines missed percent" for the scoped files of an lcov file, then each file's missed lines.
summarize() {
  awk -v scope="$scope" '
    /^SF:/ {
      path = substr($0, 4); file = path; sub(/^.*\/crates\//, "crates/", file); keep = (file ~ scope)
      cutoff = 1000000000
      if (keep) {
        # the test module starts at the top-level `#[cfg(test)]` (and any attributes after it) right before a `mod`
        n = 0; at = 0
        while ((getline line < path) > 0) {
          n++
          if (line ~ /^#\[cfg\(test\)\]/) { if (!at) at = n; continue }
          if (at && line ~ /^#\[/) continue
          if (at && line ~ /^(pub(\([a-z]+\))? )?mod [A-Za-z_][A-Za-z0-9_]*/) { cutoff = at; break }
          at = 0
        }
        close(path)
      }
    }
    keep && /^DA:/ {
      split(substr($0, 4), a, ",")
      if (a[1] + 0 >= cutoff) next
      if (a[2] == 0) { missed[file]++; miss[file] = miss[file] " " a[1] }
      lines[file]++
    }
    END {
      for (f in lines) printf "%-62s %5d %5d %7.2f%%\n", f, lines[f], missed[f] + 0, 100 * (lines[f] - missed[f]) / lines[f] | "sort"
      close("sort")
      for (f in lines) if (missed[f]) print "  missed " f ":" miss[f]
    }' "$1"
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
  if ! cargo llvm-cov --no-report --no-fail-fast "${args[@]}"; then
    echo "(some unit tests failed; coverage is still collected)"
    failed=1
  fi
  cargo llvm-cov report --lcov --output-path "$out/white.lcov" >/dev/null
fi

if [ "$only" = both ] || [ "$only" = black ]; then
  echo "==> black box: instrumented neoc, the Lute scoreboard and the features"
  gates+=(black)
  rm -f "$out/black.lcov"
  cargo llvm-cov clean --profraw-only
  target="$PWD/target/llvm-cov-target"
  export CARGO_LLVM_COV_TARGET_DIR="$target" CARGO_LLVM_COV_BUILD_DIR="$target"
  eval "$(cargo llvm-cov show-env --sh)"
  export CARGO_TARGET_DIR="$target"
  cargo build -p neoc
  neoc="$target/debug/neoc"
  if ! scripts/lute.sh run scripts/lute-tests.luau --neoc "$neoc"; then
    echo "(scoreboard reported failures; coverage is still collected)"
    failed=1
  fi
  if ! NEOC="$neoc" cargo test -p neoc --test features; then
    echo "(some features failed; coverage is still collected)"
    failed=1
  fi
  # every instrumented process wrote a profile; the report merges them (in a shell without the build's variables)
  env -u CARGO_LLVM_COV -u CARGO_LLVM_COV_SHOW_ENV -u CARGO_LLVM_COV_TARGET_DIR -u CARGO_LLVM_COV_BUILD_DIR \
    -u RUSTC_WRAPPER -u CARGO_TARGET_DIR cargo llvm-cov report --lcov --output-path "$out/black.lcov" >/dev/null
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
  echo "==> $gate box: line coverage of the Lute source"
  echo "file  lines  missed  line%"
  summarize "$out/$gate.lcov" | tee "$out/$gate.txt"
  if grep -q '^  missed ' "$out/$gate.txt"; then
    echo "(the $gate box gate misses lines)"
    failed=1
  fi
done
echo "reports kept in $out; delete target/llvm-cov-target when done"
exit "$failed"
