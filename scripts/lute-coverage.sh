#!/usr/bin/env bash
# Line coverage of the Lute compatibility code against fd-build's two gates (each 100% of lines):
#   white box: the unit tests beside the code (cargo test of the scoped crates);
#   black box: the built `neoc` through the real host, driven by the Lute scoreboard (scripts/lute-tests.ts) and the
#              cucumber features (cargo test -p neoc --test features, which takes the binary from $NEOC).
# Prints, for each, the per-file line coverage of the scoped source only (the `#[cfg(test)]` module of a file is not
# counted) and the lines that are missed. Each gate writes its lcov and its table under the out-dir.
#
#   scripts/lute-coverage.sh [out-dir] [white|black|summary]
#
# Default out-dir target/lute-coverage; with no second argument both gates run (a cold build takes a long while).
# `summary` only prints the tables of the lcov files an earlier run left. Needs cargo-llvm-cov, llvm-tools and bun:
#   cargo install cargo-llvm-cov --locked && rustup component add llvm-tools-preview
# The instrumented build lives in target/llvm-cov-target (several GB): delete it when done.
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-target/lute-coverage}"
only="${2:-both}"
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
        cmd = "grep -n -m1 \"^#\\[cfg(test)\\]\" \"" path "\""
        if ((cmd | getline hit) > 0) { split(hit, h, ":"); cutoff = h[1] }
        close(cmd)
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

if [ "$only" = both ] || [ "$only" = white ]; then
  echo "==> white box: unit tests of the scoped crates"
  cargo llvm-cov clean --workspace
  args=()
  for p in "${packages[@]}"; do args+=(-p "$p"); done
  cargo llvm-cov --no-report --no-fail-fast "${args[@]}" || echo "(some unit tests failed; coverage is still collected)"
  cargo llvm-cov report --lcov --output-path "$out/white.lcov" >/dev/null
fi

if [ "$only" = both ] || [ "$only" = black ]; then
  echo "==> black box: instrumented neoc, the Lute scoreboard and the features"
  cargo llvm-cov clean --profraw-only
  target="$PWD/target/llvm-cov-target"
  export CARGO_LLVM_COV_TARGET_DIR="$target" CARGO_LLVM_COV_BUILD_DIR="$target"
  eval "$(cargo llvm-cov show-env --sh)"
  export CARGO_TARGET_DIR="$target"
  cargo build -p neoc
  neoc="$target/debug/neoc"
  bun scripts/lute-tests.ts --neoc "$neoc" || echo "(scoreboard reported failures; coverage is still collected)"
  NEOC="$neoc" cargo test -p neoc --test features
  # every instrumented process wrote a profile; the report merges them (in a shell without the build's variables)
  env -u CARGO_LLVM_COV -u CARGO_LLVM_COV_SHOW_ENV -u CARGO_LLVM_COV_TARGET_DIR -u CARGO_LLVM_COV_BUILD_DIR \
    -u RUSTC_WRAPPER -u CARGO_TARGET_DIR cargo llvm-cov report --lcov --output-path "$out/black.lcov" >/dev/null
fi

for gate in white black; do
  if [ -f "$out/$gate.lcov" ]; then
    echo "==> $gate box: line coverage of the Lute source"
    echo "file  lines  missed  line%"
    summarize "$out/$gate.lcov" | tee "$out/$gate.txt"
  fi
done
echo "reports kept in $out; delete target/llvm-cov-target when done"
