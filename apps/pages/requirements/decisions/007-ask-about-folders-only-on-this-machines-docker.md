---
type: decision
decided_on: 2026-11-30
---

# Ask about folders only on this machine's Docker

The window checks that a folder exists and is a folder only when Docker runs on this machine. On another Docker, the path is taken as given.

## Rationale

A path on another machine cannot be checked from here, and refusing it would make the other Docker unusable. The cost is that a wrong path on another Docker shows only as an empty site. Judgement; recorded as an open question.

## Related

- Story: [Add a site](../stories/004-add-a-site.md)
- Story: [Know when a folder is missing](../stories/010-know-when-a-folder-is-missing.md)
- Story: [Choose which Docker](../stories/012-choose-which-docker.md)
- Design: [Pages window](../designs/002-pages-window.md)
