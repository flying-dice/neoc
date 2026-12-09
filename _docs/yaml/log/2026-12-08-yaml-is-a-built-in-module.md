# 2026-12-08 · YAML is a built-in module, `@neoc/yaml`

**Observation.** The user decided that YAML parsing belongs in neoc's batteries and not in a vendored native module. `require("@neoc/yaml")` is built in (crate `neoc-vm-lib-yaml`, over `serde-saphyr` 3, which replaced `serde_yaml` before commit because `serde_yaml`'s `unsafe-libyaml` is unmaintained, RUSTSEC-2024-0449, and `cargo deny` refuses it) with `decode_string`, `decode`, `encode` and `encode_to`, the API of the former `vnd:serde_yaml` and of the `serde-yaml` native module. NeoCloud offers it to apps as one catalog row.

**Conditions.** From neoc 0.3.0, a script granted `@neoc/yaml` (`--allow`, `NEOC_ALLOW`, `neoc.json`); on NeoCloud, an app that declares and is granted it.

**Consequence.** A script that read YAML through `vnd:serde_yaml` or the native `serde_yaml` library requires `@neoc/yaml` instead and needs no library on disk and no `.luaurc` alias. This supersedes the YAML half of [the vendor modules left neoc](../../extending-vm/log/2026-12-06-vendor-modules-left-neoc.md) and the "YAML is a native module too" line in [Native modules on NeoCloud](../../extending-vm/neocloud.md); TOML and the other vendor modules are unchanged.

**Evidence.** [Story 039](../../../crates/neoc/requirements/stories/039-read-and-write-yaml.md), its [feature](../../../crates/neoc/features/039-read-and-write-yaml.feature) run against the built `neoc`, and the [module script](../../../crates/neoc-vm/tests/scripts/yaml.luau) type-checked in strict mode against the generated definitions.
