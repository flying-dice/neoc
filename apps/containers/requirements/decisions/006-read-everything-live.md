---
type: decision
decided_on: 2026-11-30
---

# Read everything live; keep only recipes

The window shows what Docker holds now and keeps nothing of its own except image recipes and the chosen Docker. Changes made elsewhere appear without a refresh.

## Rationale

A copy of Docker’s state can only drift from it. Reading live means the window is never the reason a person is wrong about their system, and an agent’s or a terminal’s changes are simply visible. Recipes have no home in Docker, so they are the one thing kept.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Design: [Agent containers](../designs/001-agent-containers.md)
- Story: [Stay current with Docker](../stories/020-stay-current.md)
- Story: [Build images from recipes](../stories/014-build-from-recipes.md)
