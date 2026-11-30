---
type: story
importance: "Must have"
---

# Stay current with Docker

As a person with Docker also used elsewhere, I want to see changes made outside this window, so that the lists are never stale.

## Acceptance criteria

- A change made by anything else (a terminal, an agent, Compose) appears in the lists and the open inspector without a refresh.
- Changes that arrive in a burst are applied together, within about a third of a second.
- The open container, image, volume or network stays open when it still exists and closes when it is gone.
- The scroll position and the field the person is typing in are not disturbed by a refresh.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Decision: [Read everything live; keep only recipes](../decisions/006-read-everything-live.md)
