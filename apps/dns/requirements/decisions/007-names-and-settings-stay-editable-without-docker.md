---
type: decision
decided_on: 2026-11-30
---

# Names and settings stay editable without Docker

When Docker cannot be reached, only Overview (the switch) and Log are blocked. Names and Settings can still be read and changed, and agents can still add and remove names.

## Rationale

The names are the person's data and do not need a container to be edited; blocking them would make a Docker outage look like data loss. The server catches up when Docker is back.

## Related

- Story: [Add a name](../stories/004-add-a-name.md)
- Story: [Choose which Docker runs the server](../stories/010-choose-which-docker-runs-the-server.md)
- Design: [DNS window](../designs/002-dns-window.md)
