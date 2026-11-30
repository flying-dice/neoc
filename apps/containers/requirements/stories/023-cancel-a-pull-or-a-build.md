---
type: story
importance: "Could have"
---

# Cancel a pull or a build

As a person who started a long pull or build by mistake, I want to cancel it, so that I do not wait it out.

## Acceptance criteria

- A pull or build in progress shows Cancel.
- Cancelling stops the work, keeps what Docker already holds, and says it was cancelled.
- A cancelled build records no failure on its recipe.

## Related

- Design: [Containers window: known limits](../designs/002-containers-window.md#known-limits-and-decisions-needed)
