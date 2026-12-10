---
type: story
importance: "Must have"
---

# Author a package

As a package author, I want to scaffold a Luau or Rust/Cargo package, share its source and publish a version with the neoc GitHub commands, so that somebody else can install it by name.

## Acceptance criteria

- `neoc init` can scaffold a usable Luau project or a native Cargo project. Existing project kind flags remain valid.
- The GitHub command group exposes a way to share a project and a way to publish a version. Authors can discover both commands before authenticating.
- An author can use the same publish flow to release tagged Luau source or a native package with the required target artifacts. Native compilation uses `cargo build --release`. The release flow handles the Git and GitHub operations. A clean project can install the released version by name.

The first executable scenarios cover criteria 1 and 2. The release proof for criterion 3 follows the target, authentication and GitHub integration decisions in the [plan](../../../../plans/package-management-and-creation.md#open-decisions).

## Related

- [neoc init flow](../designs/003-neoc-init.md)
- [Native module contract](../designs/004-native-module-contract.md)
- [Publish a native package](035-publish-a-native-package.md)
