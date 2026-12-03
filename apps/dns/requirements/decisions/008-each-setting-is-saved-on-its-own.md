---
type: decision
decided_on: 2026-11-30
---

# Each setting is saved on its own

Port and Upstream Servers each have their own screen and their own Save and Revert. Log Every Question changes at once.

## Rationale

Every saved change makes the server run again, so saving one setting at a time means one short interruption each and a field-level error that belongs to one screen. A switch is the one control people expect to act at once.

## Related

- Story: [Change the port, upstream servers and logging](../stories/007-change-the-port-upstream-servers-and-logging.md)
- Design: [DNS window](../designs/002-dns-window.md)
