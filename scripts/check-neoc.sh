#!/usr/bin/env bash
# The pre-PR gate for the Rust workspace (neoc, its runtime crates and NeoCloud): it needs Rust, cargo-deny and
# luau-lsp (the pinned version, on PATH). Every step must pass exactly as written; the first failure stops the run.
#
# It is fast on purpose (iteration speed is a requirement): what takes minutes is not here but in
# scripts/check-slow.sh.
#
# NEOC_REQUIRE_LUAU_LSP=1 is set here: a missing luau-lsp fails the strict-mode check of the VM's test scripts
# (crates/neoc-vm/tests/it/strict_luau.rs) instead of skipping it.
set -euo pipefail
cd "$(dirname "$0")/.."
export NEOC_REQUIRE_LUAU_LSP=1

step() { printf '\n==> %s\n' "$*"; }

step "cargo fmt --check"
cargo fmt --check

step "cargo clippy --workspace --all-targets -- -D warnings"
cargo clippy --workspace --all-targets -- -D warnings

# `neoc-*` is the runtime: neoc-vm, neoc-vm-core, neoc-vm-std and the neoc-vm-lib-* module crates.
step "cargo test -p neoc -p 'neoc-*'"
cargo test -p neoc -p 'neoc-*'

# No test reaches the internet (the @neoc/http and @neoc/websocket ones run against servers in the process); `cargo deny check` below needs
# network.

step "scripts/check-toolchain-pin.sh"
scripts/check-toolchain-pin.sh

step "cargo deny check"
cargo deny check

step "cargo check --workspace --all-targets --locked"
cargo check --workspace --all-targets --locked

printf '\nneoc checks passed\n'
