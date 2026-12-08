# neoc-vm-lute-crypto: `@lute/crypto`

Lute's `@lute/crypto` module for neoc: digests (MD5, SHA-1, SHA-256, SHA-512, BLAKE2b-256) of a string or a buffer,
`secretbox` (libsodium's XSalsa20-Poly1305: `keygen`, `seal`, `open`) and `password` (libsodium's Argon2id password
hashing: `hash`, `verify`). A script loads it with `require("@lute/crypto")` once it is granted
(`neoc run --allow @lute/crypto`, `NEOC_ALLOW`, `neoc.json` or `-A`). The grant trusts the script with everything the
module can do ([decision 031](../../neoc/requirements/decisions/031-a-grant-trusts-everything-the-module-can-do.md)).

The algorithms are Lute's, byte for byte, so a box sealed under Lute opens here and the other way round, and a
password hash made by either verifies under both.

## The reference

Lute v1.0.0, pinned as the submodule `crates/neoc-vm-lute/lute`:

- `definitions/crypto.luau`: the API and its types (`digest`, `hash`, `secretbox.keygen`/`seal`/`open`,
  `password.hash`/`verify`).
- `lute/crypto/src/crypto.cpp`: the behaviour, which wins where it differs from the definitions (error messages, the
  argument checks, a number taken as its string form, `crypto.hash` left writable).

Where neoc differs from Lute, story 030 records it
(`crates/neoc/requirements/stories/030-run-my-lute-project-unchanged.md`): `crypto.hash` is frozen as the definition
says, where Lute leaves it writable ([`.issues/lute/the-crypto-hash-table-is-writable.md`](../../../.issues/lute/the-crypto-hash-table-is-writable.md)),
and a failed `crypto_pwhash_str` of any cause is reported as Lute reports a memory limit.

## Layout

| Path | What |
| --- | --- |
| `src/lib.rs` | the module table, the algorithms (RustCrypto crates, libsodium's formats) and the argument checks, worded as Lute words them |
| `src/lib_tests.rs` | unit tests: the published vectors, each wrong call, the strings `password.verify` accepts and refuses |
| `features/*.feature` | the module's capabilities as user stories, run against the built `neoc` |

## Tests

The features are the black-box specification: each is a story in the user's words, and each scenario runs a Luau
script through the built `neoc` binary, granted as a user grants it, and checks what it printed and its exit status.
Each expected output is what the pinned Lute prints for the same script (`scripts/lute.sh run <file>`). They run in
`neoc`'s cucumber suite (`crates/neoc/tests/features.rs`), which finds the `features/` folder of every runtime crate.
The unit tests cover the variants the stories leave out and the one failure only the system can cause (hashing that
cannot be done), through a seam. A password hash costs 1 GiB and several seconds, as under Lute, so the unit tests
hash at 8 MiB (`PWHASH_MEMORY_KIB` under `cfg(test)`) and the features hash once.

```sh
# the unit tests
cargo test -p neoc-vm-lute-crypto

# this crate's features alone, against the neoc cargo builds (an absolute --input replaces the folders the runner finds)
cargo test -p neoc --test features -- --input "$PWD/crates/neoc-vm-lute-native/crypto/features/*.feature"

# both coverage gates for this crate (white box: the unit tests; black box: the instrumented neoc driven by these
# features alone), each 100% of the lines of src/ less those marked `coverage-excluded` (both gates) or
# `coverage-unit-only` (the black box); the markers are listed and counted at the end
scripts/lute.sh run scripts/lute-coverage.luau target/coverage-crypto both neoc-vm-lute-crypto
```

A scenario tagged `@lute-bug` pins neoc's behaviour where Lute is buggy (the issue is logged under `.issues/lute/`); its
expected output is neoc's.
