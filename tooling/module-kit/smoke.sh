#!/usr/bin/env bash
# Smoke test of a neoc-module-kit image, run from anywhere in a NeoC checkout (images.yml runs it on every build):
#
#   tooling/module-kit/smoke.sh IMAGE
#
# The image runs; its neoc is this checkout's (the commit, when REVISION was given, and the module ABI this checkout's
# Cargo.lock declares); `spec` builds, checks, benches and specs the example module against OpenResty's cjson; both
# coverage gates pass on it, and fail on a copy with a line nothing runs, naming that line; the kit refuses a
# library built for another ABI, naming the fix; doctor --strict finds nothing wrong with the example itself, only the
# rules of a repository it cannot meet inside NeoC's tree; it refuses a plain mlua module, naming the DRY rules, and a
# reserved module name or @ grant, naming the fix; the kit's unit tests pass; and, given a Lute binary, the example
# benches against Lute's own library.
set -euo pipefail
image="${1:?usage: tooling/module-kit/smoke.sh IMAGE}"
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"

docker run --rm "$image" --help > /dev/null

# The ABI crates/neoc-abi/build.rs derives: its interface number and the Luau and mlua versions in Cargo.lock.
locked() { awk -v name="$1" '$0 == "name = \"" name "\"" { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock; }
interface="$(sed -nE 's/^const INTERFACE: u32 = ([0-9]+);/\1/p' crates/neoc-abi/build.rs)"
luau="$(locked luau0-src)"
expected="neoc-module/$interface luau/${luau#*+luau} mlua/$(locked mlua)"
abi="$(docker run --rm --entrypoint neoc "$image" module abi)"
[ "$abi" = "$expected" ] || { echo "the kit's neoc loads '$abi'; this checkout declares '$expected'" >&2; exit 1; }
echo "kit neoc ABI: $abi"
if [ -n "${REVISION:-}" ]; then
  docker run --rm --entrypoint neoc "$image" --version | grep -qx "commit: $REVISION" \
    || { echo "the kit's neoc is not commit $REVISION" >&2; docker run --rm --entrypoint neoc "$image" --version >&2; exit 1; }
fi

# A scratch folder for the cases below, inside the checkout so the image sees it.
stale="$(mktemp -d "$PWD/.kit-smoke.XXXXXX")"
# the kit writes as root: remove the folder from inside the image too
trap 'docker run --rm -v "$PWD:/work" --entrypoint rm "$image" -rf "/work/${stale#"$PWD"/}"; rm -rf "$stale"' EXIT

example=tooling/module-kit/example/bench/kit.toml
docker run --rm -v "$PWD:/work" "$image" --config "$example" doctor
# The example is written as a module repository is, so doctor --strict finds nothing wrong with the module itself. Inside
# NeoC's tree it cannot meet the rules of a repository (one crate at the root, the workflows, the skills, the licence
# files) or pin the NeoC crates by git, and it gates no operation: those must be the only findings.
docker run --rm -v "$PWD:/work" "$image" --config "$example" doctor --strict > "$stale/strict.txt" 2>&1 || true
grep -q '^pins match this kit' "$stale/strict.txt" || { cat "$stale/strict.txt" >&2; exit 1; }
unexpected="$(grep -E '^\s+- \[' "$stale/strict.txt" \
  | grep -vE '^\s+- \[(workflows|skill|licence)\] ' \
  | grep -vE '^\s+- \[neoc-crates\] Cargo.toml \[(dev-)?dependencies\] must have .*\(not a path' \
  | grep -vE '^\s+- \[layout\] the module.s crate is .*, not the repository root' \
  | grep -vE '^\s+- \[performance\] no \[\[reference\]\] gates an operation' || true)"
[ -z "$unexpected" ] || { echo "doctor --strict finds the example breaking a module rule:" >&2; echo "$unexpected" >&2; exit 1; }
echo "doctor --strict: the example breaks only the rules of a repository inside NeoC's tree"
docker run --rm -v "$PWD:/work" "$image" --config "$example" spec
grep -q '"encode_ints"' tooling/module-kit/example/bench/out/bench.json
grep -q "^neoc-module-kit .*module ABI $abi" tooling/module-kit/example/bench/out/bench.md
docker run --rm -v "$PWD:/work" "$image" --config "$example" spec --coverage --no-bench
docker run --rm -v "$PWD:/work" "$image" --config "$example" coverage-units
grep -q ": pass$" tooling/module-kit/example/bench/out/coverage-features.txt
grep -q ": pass$" tooling/module-kit/example/bench/out/coverage-units.txt

# A library built for another ABI (the neoc-module test fixture's stale-abi variant) is refused with the fix.
cat > "$stale/kit.toml" <<'EOF'
[module]
name = "hello_native"
path = "../crates/neoc-module/tests/fixture"
features = ["stale-abi"]

[[reference]]
name = "openresty-cjson"
EOF
# A line neither the spec nor the unit tests run fails both gates, which name it. The feature gate passing on the
# example above shows that neoc processes which loaded the instrumented library wrote their profiles.
uncovered="$stale/uncovered"
cp -R tooling/module-kit/example "$uncovered"
rm -rf "$uncovered/bench/out" "$uncovered/target"
perl -pi -e 's|"\.\./\.\./\.\./crates/|"../../crates/|g' "$uncovered/Cargo.toml"
perl -pi -e 's/^(        let mut out = String::with_capacity)/        if list.len() > 1_000_000 {\n            return Err(mlua::Error::runtime("too long"));\n        }\n$1/' "$uncovered/src/lib.rs"
grep -q 'too long' "$uncovered/src/lib.rs"
for gate in "spec --coverage --no-bench" coverage-units; do
  # shellcheck disable=SC2086
  if docker run --rm -v "$PWD:/work" "$image" --config "${uncovered#"$PWD"/}/bench/kit.toml" $gate > "$stale/gate.txt" 2>&1; then
    echo "$gate passed with a line that never runs" >&2; exit 1
  fi
  grep -q 'src/lib.rs:[0-9]*: return Err(mlua::Error::runtime("too long"));' "$stale/gate.txt" || { cat "$stale/gate.txt" >&2; exit 1; }
  echo "$gate fails on a line that never runs:"; grep -B1 -A1 'too long' "$stale/gate.txt" | grep -v '^--$'
done

if docker run --rm -v "$PWD:/work" "$image" --config "${stale#"$PWD"/}/kit.toml" build 2> "$stale/err.txt"; then
  echo "the kit accepted a library built for another ABI" >&2; exit 1
fi
if ! grep -q "would not load" "$stale/err.txt" || ! grep -q "neoc-module = " "$stale/err.txt"; then
  cat "$stale/err.txt" >&2; exit 1
fi
echo "kit refuses a stale ABI:"; grep -A3 "would not load" "$stale/err.txt"

# A plain mlua module (the same fixture: mlua of its own, #[mlua::lua_module], abi!) is refused by doctor --strict,
# naming the DRY rules it breaks.
if docker run --rm -v "$PWD:/work" "$image" --config "${stale#"$PWD"/}/kit.toml" doctor --strict > "$stale/plain.txt" 2>&1; then
  echo "doctor --strict accepted a module that depends on mlua itself and writes its own entry" >&2; exit 1
fi
# shellcheck disable=SC2016 # the backticks are the message's, not a command
if ! grep -q '\[one-pin\] Cargo.toml \[dependencies\] depends on mlua itself' "$stale/plain.txt" \
  || ! grep -q '\[entry\] src/lib.rs has `#\[mlua::lua_module\]`' "$stale/plain.txt"; then
  cat "$stale/plain.txt" >&2; exit 1
fi
echo "doctor --strict refuses a plain mlua module:"; grep -E '^\s+- \[(one-pin|entry)\]' "$stale/plain.txt"

# The kit's own unit tests (the lute reference kind, doctor's name rules), run by the image's Python.
docker run --rm -e PYTHONDONTWRITEBYTECODE=1 -v "$PWD:/work" --entrypoint python3 "$image" \
  -m unittest discover -s /work/tooling/module-kit -p 'test_*.py'

# doctor refuses a module named for a reserved namespace and a grant that starts with @, with or without --strict,
# saying why and what to use.
cat > "$stale/reserved.toml" <<'EOF'
[module]
name = "std"
path = "../tooling/module-kit/example"

[bench]
allow = ["@kit_example"]

[[reference]]
name = "openresty-cjson"
EOF
for strict in "" "--strict"; do
  # shellcheck disable=SC2086
  if docker run --rm -v "$PWD:/work" "$image" --config "${stale#"$PWD"/}/reserved.toml" doctor $strict > "$stale/reserved.txt" 2>&1; then
    echo "doctor $strict accepted a module named std with a @ grant" >&2; exit 1
  fi
  if ! grep -q "reserved namespace @std" "$stale/reserved.txt" || ! grep -q "never an alias" "$stale/reserved.txt"; then
    cat "$stale/reserved.txt" >&2; exit 1
  fi
done
echo "doctor refuses reserved names and @ grants:"; grep -E '^\s+- \[names\]' "$stale/reserved.txt" | cut -c1-160

# The example against Lute's own library, when a Lute 1.0.0 binary is given (KIT_SMOKE_LUTE=/path/to/lute): the kit
# never fetches Lute, so the job that has the pinned binary opts in.
if [ -n "${KIT_SMOKE_LUTE:-}" ]; then
  docker run --rm -v "$PWD:/work" -v "$KIT_SMOKE_LUTE:/usr/local/bin/lute:ro" -e LUTE=/usr/local/bin/lute "$image" \
    --config tooling/module-kit/example/bench/kit-lute.toml bench > "$stale/lute-bench.txt"
  grep -q '| encode_ints | lute-std-json |.*| pass' "$stale/lute-bench.txt" || { cat "$stale/lute-bench.txt" >&2; exit 1; }
  grep -q '"lute": "1.0.0"' tooling/module-kit/example/bench/out/bench.json
  echo "bench against Lute:"; grep '| encode_ints | lute-std-json |' "$stale/lute-bench.txt"
else
  echo "bench against Lute skipped: set KIT_SMOKE_LUTE to a Lute 1.0.0 binary"
fi
echo "neoc-module-kit smoke test passed"
