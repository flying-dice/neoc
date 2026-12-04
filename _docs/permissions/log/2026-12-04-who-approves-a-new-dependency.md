# 2026-12-04 · Who approves a new dependency?

A new `require` inside a helper is checked when the helper executes it. With neoc, a script runner can authorize that module for a single invocation. `--no-prompt` makes a missing dependency visible in CI without waiting for input. [CLI grant flags](../../../crates/neoc/requirements/stories/003-grant-modules-with-flags.md)

On NeoCloud the grant belongs to the deployed app and outlives a revision. A catalog release that adds a capability pauses for an operator. Acceptance reconciles the *whole* declared set, so accepting one new module can also revoke an older one. This explains why the release manifest and the Environment page can show different lists before approval. [Release approval story](../../../crates/neocloud/requirements/stories/018-hold-a-release-that-asks-for-more-modules.md)
