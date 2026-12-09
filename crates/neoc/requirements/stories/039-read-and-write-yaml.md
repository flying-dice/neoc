---
type: story
importance: "Must have"
---

# Read and write YAML

As a script author (and a NeoCloud app author), I want `require("@neoc/yaml")` to read a YAML document into a plain table and write a table as YAML, so that a project's configuration and front matter need no dependency of their own and a tool that read YAML through the former `vnd:serde_yaml` module runs on neoc unchanged.

YAML is a battery, not a native module: the user decided on 2026-12-08 that it is built into neoc, beside `@neoc/ini` and `@neoc/csv`, and not shipped as a vendored native module (see [design 007](../designs/007-vendored-native-plugins.md)).

## Acceptance criteria

1. `@neoc/yaml` is a built-in module with the four functions of the former `vnd:serde_yaml`: `decode_string(text)`, `decode(reader)`, `encode(value)` and `encode_to(value, writer)`. It is granted like any built-in (`--allow @neoc/yaml`, `NEOC_ALLOW`, `neoc.json`) and refused, naming the module, when it is not (story 003). It opens no file, network or process: `decode` and `encode_to` take `@neoc/io`-style readers and writers the script already holds.
2. `encode` writes a plain table as one YAML document, mappings with their keys sorted; `decode_string` reads it back as the same table. A table without holes is a sequence, any other table a mapping, `nil` is `null`, a number that is not finite is written `null`.
3. A text a YAML parser would misread is quoted by `encode` and read back as the same string: a description holding `: `, ` #`, a leading `-`, `@`, `!`, `&`, `*`, `[`, quotes, a line break, or that is itself `null`, `yes`, `1.5`, `~` or empty comes back byte for byte.
4. A document is read as plain data: an alias is a copy, a timestamp is its text, a key that is a number or a boolean is its text, YAML `null` is `nil` (an empty text is `nil` with no error). A tagged value (`!Tag x`), a key that is a sequence or a mapping, and a text of several documents are refused.
5. A failure is a returned, typed error, never a raise: `decode_string` returns `nil, err` with `err.kind` `syntax` (with `line`, `column` and `reason`) or `invalid`; `encode` returns `nil, err` with `kind` `unsupported`; `decode` and `encode_to` add `io` for the reader's or writer's own failure. `tostring(err)` names the operation (`yaml.decode_string`).
6. Hostile input is bounded: the text is held to 8 MiB before the parser sees it (more is an `invalid` error); the parser itself stops at 200,000 nodes or 8 MiB of scalar text, **counting an alias as what it expands to**, and at 128 levels of nesting (each a `syntax` error, never a stack overflow), before any table is built, for `decode_string` and `decode` alike; `encode` and `encode_to` hold the script's value to the same node and byte limits, to 128 levels of nesting and to being a tree in **one walk of the Lua value that counts each node and scalar byte before copying it**, by the shape that is written (a list is its items `1..=len` with `nil` slots counted as the `null`s they are written as, a vector is a list of its three components, a mapping its keys and values; a table shared by two routes counts each time), and refuse what is past them, or contains itself, with `unsupported`, writing nothing; a function, thread, userdata or buffer anywhere inside is refused as an argument naming the argument. A document or value exactly at a limit is accepted.
7. The module is typed: `tooling/neoc-types/types/neoc/yaml.luau` is generated from the module's declarations, and a strict-mode script that uses every function type-checks against it.
8. NeoCloud offers `@neoc/yaml` to apps as one catalog row. An app that declares it without a grant is refused with the grant message ("isn't granted to <app>"); an app granted it can encode and decode. The NeoCloud sandbox gives it no more than neoc does.

**Status today:** met 1 to 8 on Windows x86-64 and Linux x86-64 under WSL (2026-12-08), after the parser moved from `serde_yaml` to `serde-saphyr` and the limits were added. Checks: `cargo test -p neoc-vm-lib-yaml` (29 unit tests: the ported `serde-yaml` tests, YAML-special strings, and at-the-limit and one-past tests for input bytes, nodes, alias expansion and written values, cycles, depth and shared tables, for `decode_string`, `decode` and `encode`); `cargo test -p neoc --test features -- --input "$PWD/crates/neoc/features/039-read-and-write-yaml.feature"` (9 scenarios on the built `neoc`: criteria 1 to 6); `cargo test -p neoc-vm --test it scripts` and `cargo test -p neoc-types` with luau-lsp (`NEOC_REQUIRE_LUAU_LSP=1`; criterion 7); `cargo test -p neocloud-sandbox --test yaml_module` and its lib tests (criterion 8); `cargo deny check`: advisories, bans, licenses and sources ok (its one warning is an unrelated yanked `pin-project-lite`). The unit tests, the feature and the sandbox test also pass on Linux x86-64 under WSL.

## Notes

- The implementation is `crates/neoc-vm-lib/yaml` (`neoc-vm-lib-yaml`), over `serde-saphyr` 3 (safe Rust, maintained, with `include` features off), not `serde_yaml`: that crate and its `unsafe-libyaml` are unmaintained (RUSTSEC-2024-0449) and `cargo deny` refuses them, so no exception is made. The parser's `Options` and `Budget` carry the limits and the compatibility settings (tags refused, `<<` an ordinary key, duplicate keys refused, `.nan` and `.inf` read as `null`, only `true` and `false` are booleans). The module keeps the `serde-yaml` native module's API, error shapes and tests, with its own plain-data type (`Plain`) rather than `serde_json::Value`: the `neoc` build has `serde_json`'s `raw_value` feature on, under which `Value` would read a mapping that has the key `$serde_json::private::RawValue` as something else, so such a mapping is checked as an ordinary one (scenario in the feature, unit test with the feature on). Two differences from `serde_yaml`'s output, both valid YAML that reads back the same: a key that YAML 1.1 reads as a boolean (`on`, `n`) and a text that needs quoting are written double-quoted (`"on": true`, `description: "Key: value # not a comment"`).
- Not offered: YAML anchors and tags on write, multiple documents, comments or formatting preserved on a round trip.

## Related

- Feature: [039 Read and write YAML](../../features/039-read-and-write-yaml.feature)
- Story: [Use the built-in modules for common needs](018-use-built-in-modules.md), [Grant modules with flags](003-grant-modules-with-flags.md), [Every runtime API is typed in my editor](032-every-runtime-api-is-typed.md)
- Design: [Built-in module catalogue](../designs/006-built-in-module-catalogue.md)
- Guide: [YAML in neoc](../../../../_docs/yaml/neoc.md), [YAML in NeoCloud](../../../../_docs/yaml/neocloud.md)
