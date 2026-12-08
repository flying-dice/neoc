#!/usr/bin/env bash
# End-to-end proof of concept of decision 041 (NEOC-748). Run from anywhere: tooling/packaging-poc/demo.sh
#
# Real: Lute v1.0.0's Loom (scripts/lute.sh), released neoc 0.3.0 (downloaded and checked against SHA256SUMS),
#       fast_hash built from examples/fast_hash, and simd_json's published v0.1.0 release from GitHub.
# Stand-ins: forge/ served on 127.0.0.1:8765 (an artifact host laid out as Loom fetches), tools/neoc_poc.py (would be
#       neoc subcommands), fast_hash's macOS binary (a stub: no Mac toolchain in CI or here).
#
# Needs: python3, cargo, readelf, curl. RUST_TOOLCHAIN=stable overrides the repository's pinned toolchain for cargo.
set -u
POC="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$POC/../.." && pwd)"
T="python3 $POC/tools/neoc_poc.py"
CARGO=(cargo ${RUST_TOOLCHAIN:+"+$RUST_TOOLCHAIN"})
step() { printf '\n== %s\n' "$*"; }
show() { printf '$ %s\n' "$*"; "$@"; echo "(exit $?)"; }

cd "$POC"
rm -rf .cache forge apps/*/.neoc apps/*/Packages apps/*/dist apps/*/loom.lock.luau apps/*/neoc.lock.json apps/*/.luaurc
mkdir -p .cache

# ---- the tools: pinned Lute, released neoc 0.3.0, fast_hash built twice (the second links the host's OpenSSL)
LUTE="$("$REPO/scripts/lute.sh" --path)"
if [ -z "${NEOC:-}" ]; then
  asset="neoc-$(uname -m | sed 's/arm64/aarch64/')-unknown-linux-gnu"; [ "$(uname)" = Darwin ] && asset="neoc-aarch64-apple-darwin"
  base=https://github.com/flying-dice/neoc/releases/download/v0.3.0
  curl -fsSL -o .cache/neoc "$base/$asset" && curl -fsSL -o .cache/SHA256SUMS "$base/SHA256SUMS"
  (cd .cache && grep " $asset\$" SHA256SUMS | sed "s/$asset/neoc/" | sha256sum -c --quiet) || { echo "neoc checksum mismatch"; exit 1; }
  chmod +x .cache/neoc; NEOC="$POC/.cache/neoc"
fi
export NEOC
"${CARGO[@]}" build -q --release --manifest-path "$REPO/examples/fast_hash/Cargo.toml" --target-dir .cache/fast_hash || exit 1
RUSTFLAGS="-C link-arg=-Wl,--no-as-needed -C link-arg=-lssl" \
  "${CARGO[@]}" build -q --release --manifest-path "$REPO/examples/fast_hash/Cargo.toml" --target-dir .cache/fast_hash_ssl || exit 1
FAST=.cache/fast_hash/release/libfast_hash.so
FAST_SSL=.cache/fast_hash_ssl/release/libfast_hash.so
# fast_hash for macOS: a stub (Mach-O header for arm64 and the ABI string); simd_json's macOS binary below is real
python3 -c "open('.cache/stub-macos.dylib','wb').write(b'\xcf\xfa\xed\xfe'+(0x0100000C).to_bytes(4,'little')+b'\0'*56+b'STUB neoc-module/1 luau/740 mlua/0.12.2\0')"
# an arm64 Linux library, to give where x64 is wanted: simd_json's real linux arm64 build
curl -fsSL https://github.com/flying-dice/neoc-vnd-simd-json/releases/download/v0.1.0/neoc-simd_json-0.1.0-aarch64-unknown-linux-gnu.tar.gz \
  | tar xzf - -O neoc-simd_json.so > .cache/arm64-linux.so || exit 1
# fast_hash claiming another Luau release in its ABI (same length, so the library is otherwise unchanged)
python3 -c "p='$FAST';d=open(p,'rb').read();open('.cache/fast_hash-luau741.so','wb').write(d.replace(b'luau/740',b'luau/741'))"

pkill -f "http.server 8765" 2>/dev/null; sleep 0.3
mkdir -p forge && python3 -m http.server 8765 --directory forge >/dev/null 2>&1 & FORGE_PID=$!
trap 'kill $FORGE_PID 2>/dev/null' EXIT
sleep 1

step "0. Authors release packages: only artifacts are published (package zip + one binary per target)"
show $T release packages/fast_hash --name fast_hash --binary linux_x64=$FAST --binary macos_arm64=.cache/stub-macos.dylib
show $T release packages/fast_hash --name fast_hash --version 0.1.1 --binary linux_x64=$FAST_SSL
echo "(publishing 0.1.1 anyway, as tooling without these checks would, for step 8)"
$T release packages/fast_hash --name fast_hash --version 0.1.1 --binary linux_x64=$FAST_SSL --unchecked >/dev/null
show $T release packages/fast_hash --name fast_hash --version 0.1.2 --binary linux_x64=.cache/stub-macos.dylib
show $T release packages/fast_hash --name fast_hash --version 0.1.3 --binary linux_x64=.cache/arm64-linux.so
show $T release packages/fast_hash --name fast_hash --version 0.1.4 --binary linux_x64=.cache/fast_hash-luau741.so
show $T release packages/hashkit --name hashkit

step "1. Develop: install with Loom, link, run in the project folder with plain neoc"
cd "$POC/apps/hasher"
show "$LUTE" pkg install
show $T link
show cat .luaurc
show cat '.neoc/deps/hashkit@v1.0.0/.luaurc' '.neoc/deps/fast_hash@v0.1.0/.luaurc'
show "$NEOC" run --allow fast_hash main.luau

step "2. Build: one .app.ntar per declared target (Windows refused: native module, decision 009)"
show $T build
show tar tf dist/hasher-1.0.0-linux_x64.app.ntar
show tar xf dist/hasher-1.0.0-linux_x64.app.ntar -O Packages/hashkit@v1.0.0/.luaurc

step "3. Run the Linux app as a server would: another folder, empty environment; the first run asks once"
mkdir -p "$POC/.cache/node" && cd "$POC/.cache/node"
APP="$POC/apps/hasher/dist/hasher-1.0.0-linux_x64.app.ntar"
show env -i PATH=/usr/bin:/bin NEOC="$NEOC" python3 "$POC/tools/neoc_poc.py" run "$APP"
show env -i PATH=/usr/bin:/bin NEOC="$NEOC" python3 "$POC/tools/neoc_poc.py" run "$APP" --yes
show env -i PATH=/usr/bin:/bin NEOC="$NEOC" python3 "$POC/tools/neoc_poc.py" run "$APP"
cd "$POC/apps/hasher"

step "4. Wrong machine, wrong kind, a compressed copy, the same bytes on rebuild"
show $T run dist/hasher-1.0.0-macos_arm64.app.ntar
cp dist/hasher-1.0.0-linux_x64.app.ntar "$POC/.cache/hasher-1.0.0.lib.ntar" && show $T run "$POC/.cache/hasher-1.0.0.lib.ntar"
show $T build --target linux_x64 --compress gz
show $T run dist/hasher-1.0.0-linux_x64.app.ntar.gz
before=$(sha256sum dist/hasher-1.0.0-linux_x64.app.ntar | cut -c1-64)
$T build --target linux_x64 >/dev/null
after=$(sha256sum dist/hasher-1.0.0-linux_x64.app.ntar | cut -c1-64)
[ "$before" = "$after" ] && echo "rebuild is byte-identical: $after" || echo "REBUILD DIFFERS: $before $after"

step "5. A deprecated built-in module is reported with the package that uses it"
show env NEOC_DEPRECATED=@std/json $T build --target linux_x64

step "6. A pure-Luau app builds for every target, Windows included"
cd "$POC/apps/greeter"
"$LUTE" pkg install >/dev/null && $T link >/dev/null
show $T build
show $T run dist/greeter-1.0.0-linux_x64.app.ntar

step "7. An app that uses @neocloud/http: no host flag; neoc refuses it, NeoCloud's label check accepts it"
cd "$POC/apps/pinger"
"$LUTE" pkg install >/dev/null && $T link >/dev/null
show $T build
show $T run dist/pinger-1.0.0-linux_x64.app.ntar --yes
show $T run dist/pinger-1.0.0-linux_x64.app.ntar --host neocloud

step "8. Works on my machine: fast_hash 0.1.1 links OpenSSL and has no macOS binary; the app build refuses it"
cd "$POC/apps/badnative"
show "$LUTE" pkg install
show $T link
show "$NEOC" run --allow fast_hash main.luau
show $T build

step "8b. A native package built for another ABI than the NeoC the app targets"
cd "$POC/apps/oldabi"
"$LUTE" pkg install >/dev/null && $T link >/dev/null
show "$NEOC" run --allow fast_hash main.luau
show $T build

step "9. A tampered pin is refused"
cd "$POC/apps/hasher"
cp neoc.lock.json "$POC/.cache/neoc.lock.json.bak"
python3 -c "import json;p='neoc.lock.json';d=json.load(open(p));d['natives']['fast_hash@v0.1.0']['binaries']['linux_x64']['sha256']='0'*64;json.dump(d,open(p,'w'),indent=2)"
show $T build --target linux_x64
cp "$POC/.cache/neoc.lock.json.bak" neoc.lock.json

step "10. simd_json as a native package, from its real v0.1.0 GitHub release (built by NeoC's release workflow)"
cd "$POC"
show $T release-from packages/simd_json --name neoc-vnd-simd-json --github flying-dice/neoc-vnd-simd-json

step "11. An app that uses simd_json: install from artifacts only, develop, build every target, run"
cd "$POC/apps/jsonapp"
show "$LUTE" pkg install
show find Packages -type f
show $T link
show "$NEOC" run --allow simd_json main.luau
show $T build
show tar tf dist/jsonapp-1.0.0-macos_arm64.app.ntar
mkdir -p "$POC/.cache/node2" && cd "$POC/.cache/node2"
show env -i PATH=/usr/bin:/bin NEOC="$NEOC" python3 "$POC/tools/neoc_poc.py" run "$POC/apps/jsonapp/dist/jsonapp-1.0.0-linux_x64.app.ntar" --yes
