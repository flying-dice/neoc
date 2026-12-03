---
type: decision
decided_on: 2026-11-30
---

# Every change remakes the server

While the server is on, adding or deleting a name, or saving a setting, makes the server again from the names and settings. The status says Running with older settings until that is done.

## Rationale

The container is rebuilt from the app's own copy (see Names and settings outlive the server), so the copy is always the truth. The cost is a brief gap in answers for the whole network at each change, which the open questions ask the owner to accept or to batch.

## Related

- Story: [Add a name](../stories/004-add-a-name.md)
- Story: [Delete a name](../stories/005-delete-a-name.md)
- Story: [Change the port, upstream servers and logging](../stories/007-change-the-port-upstream-servers-and-logging.md)
- Story: [Add a name as an agent](../stories/012-add-a-name-as-an-agent.md)
- Design: [DNS window](../designs/002-dns-window.md)
- Design: [Agent DNS](../designs/001-agent-dns.md)
