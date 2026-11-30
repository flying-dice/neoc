---
type: decision
decided_on: 2026-11-30
---

# Settings change only when saved

The port for hostnames changes when the person chooses Save, and Revert puts the saved value back. Connecting to a Docker is an explicit Connect.

## Rationale

Each change rebuilds the server, so a half-typed port must not trigger one. Judgement.

## Related

- Story: [Set the port for hostnames](../stories/011-set-the-port-for-hostnames.md)
- Story: [Choose which Docker](../stories/012-choose-which-docker.md)
- Design: [Pages window](../designs/002-pages-window.md)
