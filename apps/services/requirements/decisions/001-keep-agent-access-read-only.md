---
type: decision
decided_on: 2026-11-30
---

# Keep agent access read-only

Agents get one operation, `list_services`, and it only reads. Starting, stopping, registering and removing stay with the person.

## Rationale

A service runs with the machine's authority and can take a site down. An agent can describe what is running; acting on it needs the person's say and the person's rights, so the app does not offer it.

## Related

- Story: [List services as an agent](../stories/013-list-services-as-an-agent.md)
- Design: [Agent services](../designs/001-agent-services.md)
