---
type: decision
decided_on: 2026-11-30
---

# Agents manage names only

Agents can list the server's state and names, add a name and remove a name. Turning the server on or off, changing the port, upstream servers or logging, reading the log and choosing the Docker stay with the person.

## Rationale

Names are routine and easy to undo; the server's switch, its resolvers and its logs decide what the whole network sees. An agent that could change the upstream servers could redirect every name that is not the person's.

## Related

- Story: [List names as an agent](../stories/011-list-names-as-an-agent.md)
- Story: [Add a name as an agent](../stories/012-add-a-name-as-an-agent.md)
- Story: [Remove a name as an agent](../stories/013-remove-a-name-as-an-agent.md)
- Design: [Agent DNS](../designs/001-agent-dns.md)
