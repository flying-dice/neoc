---
type: decision
decided_on: 2026-11-30
---

# Destructive actions ask once

Removing a stack, a container, a volume, a network or a recipe, and pruning images or volumes, each ask exactly once. The question names what goes and what stays. Starting, stopping and restarting never ask.

## Rationale

One confirmation is enough to stop an accident; two for the same act trains people to click through. Wording the question with what is kept (volumes stay, images stay) lets the person decide with the facts. Reversible actions are not interrupted, so recovering a service stays one step.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Manage a stack](../stories/006-manage-a-stack.md)
- Story: [Remove a container](../stories/010-remove-a-container.md)
- Story: [Remove and prune images](../stories/013-remove-and-prune-images.md)
- Story: [Manage volumes](../stories/015-manage-volumes.md)
- Story: [Build images from recipes](../stories/014-build-from-recipes.md)
