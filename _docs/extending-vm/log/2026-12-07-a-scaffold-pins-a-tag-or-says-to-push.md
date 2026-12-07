# 2026-12-07 · A scaffold pins a published tag, or says its commit must be pushed

`neoc init --kind rust-lib` pins `neoc-module` to the neoc that wrote it. What it pins decides whether a fresh checkout builds:

- **A release neoc** (the release workflow stamps its tag) pins `tag = "v0.3.0"`. A tag is published, so the scaffold builds anywhere.
- **A development build outside a checkout** pins `rev = "<the commit it was built from>"`. On an unpushed commit that revision is not on GitHub, so `cargo build` cannot fetch it. `neoc init` now says so in its output, naming the commit and the fix: push it first.
- **Inside a checkout of neoc**, the pin is a `path`, which needs neither.

The module kit makes the same choice in the pins it asks for: a release image offers the tag, a development image its commit with the same warning. A release kit refuses a module pinned to anything but that tag or its commit.

Consequence: scaffold modules you intend to publish with a release neoc. Evidence: the `init` unit tests (`a_release_pins_its_tag_and_a_development_build_its_commit`, `only_a_pinned_commit_gets_the_push_it_first_note`) and the kit's `Pinning` tests. Guide: [writing, testing and shipping a native module](../../native-modules/neoc.md).
