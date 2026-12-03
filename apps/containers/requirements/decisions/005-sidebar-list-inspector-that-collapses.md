---
type: decision
decided_on: 2026-11-30
---

# Sidebar, list and inspector, collapsing to a stack

The first column is the sidebar (All Containers, stacks, Images, Volumes, Networks, and the Docker in use), the second is the list for what is chosen, and the third is the inspector for what is open. From 900 points wide all three show; from 700 the sidebar hides behind a button and opens over the list; below 700 the columns become a stack with back buttons, down to 360 by 420.

## Rationale

A person looks for a thing by its kind or its stack, compares candidates in a list rich enough to tell them apart, and then inspects one. Side by side, the list and inspector let a person act on one container and see the next. The collapse keeps every function at every width.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Browse containers](../stories/001-browse-containers.md)
- Story: [Inspect a container](../stories/004-inspect-a-container.md)
- Story: [Browse and pull images](../stories/012-browse-and-pull-images.md)
