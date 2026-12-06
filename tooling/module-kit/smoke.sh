#!/usr/bin/env bash
# Smoke test of a neoc-module-kit image, run from anywhere in a NeoC checkout (images.yml runs it on every build):
#
#   tooling/module-kit/smoke.sh IMAGE
#
# The image runs; its neoc is this checkout's (the commit, when REVISION was given, and the module ABI this checkout's
# Cargo.lock declares); `spec` builds, checks, benches and specs the example module against OpenResty's cjson; both
# coverage gates pass on it, and fail on a copy with a line nothing runs, naming that line; the kit refuses a
# library built for another ABI, naming the fix; and doctor --strict refuses the example, which is not a module
# repository, naming the DRY rules it breaks.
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

example=tooling/module-kit/example/bench/kit.toml
docker run --rm -v "$PWD:/work" "$image" --config "$example" doctor
# The example is a plain mlua module, not a module repository: doctor --strict refuses it, naming the DRY rules.
strict="$(mktemp)"
if docker run --rm -v "$PWD:/work" "$image" --config "$example" doctor --strict > "$strict" 2>&1; then
  echo "doctor --strict accepted the example, which depends on mlua itself and writes its own entry" >&2; exit 1
fi
grep -q '\[one-pin\] Cargo.toml \[dependencies\] depends on mlua itself' "$strict" \
  && grep -q '\[entry\] src/lib.rs has `#\[mlua::lua_module\]`' "$strict" \
  || { cat "$strict" >&2; exit 1; }
echo "doctor --strict refuses what is not a module repository:"; grep -E '^\s+- \[(one-pin|entry)\]' "$strict"
docker run --rm -v "$PWD:/work" "$image" --config "$example" spec
grep -q '"encode_ints"' tooling/module-kit/example/bench/out/bench.json
grep -q "^neoc-module-kit .*module ABI $abi" tooling/module-kit/example/bench/out/bench.md
docker run --rm -v "$PWD:/work" "$image" --config "$example" spec --coverage --no-bench
docker run --rm -v "$PWD:/work" "$image" --config "$example" coverage-units
grep -q ": pass$" tooling/module-kit/example/bench/out/coverage-features.txt
grep -q ": pass$" tooling/module-kit/example/bench/out/coverage-units.txt

# A library built for another ABI (the neoc-module test fixture's stale-abi variant) is refused with the fix.
stale="$(mktemp -d "$PWD/.kit-smoke.XXXXXX")"
# the kit writes as root: remove the folder from inside the image too
trap 'docker run --rm -v "$PWD:/work" --entrypoint rm "$image" -rf "/work/${stale#"$PWD"/}"; rm -rf "$stale"' EXIT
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
perl -pi -e 's|"../../../crates/neoc-module"|"../../crates/neoc-module"|' "$uncovered/Cargo.toml"
perl -pi -e 's/^(    let mut out = String::from)/    if list.raw_len() > 1_000_000 {\n        return Err(LuaError::runtime("too long"));\n    }\n$1/' "$uncovered/src/lib.rs"
grep -q 'too long' "$uncovered/src/lib.rs"
for gate in "spec --coverage --no-bench" coverage-units; do
  # shellcheck disable=SC2086
  if docker run --rm -v "$PWD:/work" "$image" --config "${uncovered#"$PWD"/}/bench/kit.toml" $gate > "$stale/gate.txt" 2>&1; then
    echo "$gate passed with a line that never runs" >&2; exit 1
  fi
  grep -q 'src/lib.rs:[0-9]*: return Err(LuaError::runtime("too long"));' "$stale/gate.txt" || { cat "$stale/gate.txt" >&2; exit 1; }
  echo "$gate fails on a line that never runs:"; grep -B1 -A1 'too long' "$stale/gate.txt" | grep -v '^--$'
done

if docker run --rm -v "$PWD:/work" "$image" --config "${stale#"$PWD"/}/kit.toml" build 2> "$stale/err.txt"; then
  echo "the kit accepted a library built for another ABI" >&2; exit 1
fi
if ! grep -q "would not load" "$stale/err.txt" || ! grep -q "neoc-module = " "$stale/err.txt"; then
  cat "$stale/err.txt" >&2; exit 1
fi
echo "kit refuses a stale ABI:"; grep -A3 "would not load" "$stale/err.txt"
echo "neoc-module-kit smoke test passed"
