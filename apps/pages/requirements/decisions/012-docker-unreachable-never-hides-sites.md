---
type: decision
decided_on: 2026-11-30
---

# Docker being unreachable never hides a person's sites

When Docker cannot be reached the window still shows and keeps every site, with a warning that points to Settings. Changes are kept and applied when the person chooses Try Again (the banner's button) or connects to a Docker; the window does not poll for Docker. Only Log is replaced, with an explanation.

## Rationale

Sites are the person's configuration, not Docker's. A full-screen "Docker is down" would hide the one thing they could still read and edit. Judgement; whether to apply kept changes automatically is an open question.

## Related

- Story: [Choose which Docker](../stories/012-choose-which-docker.md)
- Story: [Read the server's log](../stories/013-read-the-servers-log.md)
- Story: [Recover from a failed load](../stories/015-recover-from-a-failed-load.md)
- Design: [Pages window](../designs/002-pages-window.md)
