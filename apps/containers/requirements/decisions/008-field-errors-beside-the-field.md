---
type: decision
decided_on: 2026-11-30
---

# Field errors beside the field; Docker refusals in a banner

A problem with a typed value is one sentence under its group, in red, naming its row. Create or Save stays unavailable while any exists. A blank required field is not an error, it only keeps the button unavailable. A refusal from Docker (a port in use, a name taken elsewhere) is not about one field, so it appears in a banner at the top.

## Rationale

The person can fix a typed value where they are looking, and the button never invites a failure it already knows about. Docker’s words describe the system, not a field, and belong in one place at the top where they can be read and copied.

## Related

- Design: [Containers window](../designs/002-containers-window.md)
- Story: [Validate the container form](../stories/011-validate-the-container-form.md)
- Story: [See why something failed](../stories/019-see-failures.md)
- Story: [Create a container](../stories/007-create-a-container.md)
