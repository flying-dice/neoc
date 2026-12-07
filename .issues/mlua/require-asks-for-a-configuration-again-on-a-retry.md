# Require asks for a configuration again on a retry

- **What:** in mlua 0.12.2, when Luau's first buffer is too small for a `.luaurc` or `.config.luau`, require takes its cached copy on the first ask and calls the implementer's `config()` again for the retry. An implementer that hands its bytes over once loses the aliases of any configuration over about 1 KiB.
- **neoc:** keeps the bytes until resolution moves on (`crates/neoc-vm-core/src/luau_require.rs`, with a test over 4 KiB); [decision 027](../../crates/neoc/requirements/decisions/027-resolve-modules-by-luau-require-by-string.md) is the resolver.
- **Found:** review of local PR 7, 2026-12-07.
