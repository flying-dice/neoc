---
type: decision
decided_on: 2026-11-30
---

# Say what is wrong, and offer one way to try again

When the server is not serving as configured, a banner says what is wrong in plain words, gives Docker's reason or a fallback, and has one button, Try Again. A failed read of the log has its own banner with Retry.

## Rationale

The person cannot fix Docker from here, but rebuilding is the one thing the app can do for them. A reason lets them act on their own when the app cannot. Judgement.

## Related

- Story: [See what the server is doing](../stories/001-see-what-the-server-is-doing.md)
- Story: [Fix a server that is not serving](../stories/009-fix-a-server-that-is-not-serving.md)
- Story: [Read the server's log](../stories/013-read-the-servers-log.md)
- Story: [Recover from a failed load](../stories/015-recover-from-a-failed-load.md)
- Design: [Pages window](../designs/002-pages-window.md)
