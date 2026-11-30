---
type: story
importance: "Must have"
---

# Start, stop and restart a service

As a person managing the machine, I want to start, stop or restart a service, so that I can react without a terminal.

## Acceptance criteria

- The first action reads Stop for a running, starting or paused service and Start for any other; Restart is always available.
- While the operating system works, the row and the header show a “Waiting for the operating system” indicator and every control on that service is disabled.
- A successful change shows the new state; only that service changes.
- A service that cannot start ends in Failed and says so in a banner.
- Every action has a text label as well as a glyph.

## Related

- Design: [Services window](../designs/002-services-window.md)
- Decision: [A refused change leaves the service as it was](../decisions/004-a-refused-change-leaves-the-service-as-it-was.md)
- Decision: [Say state in words, not colour alone](../decisions/003-say-state-in-words.md)
