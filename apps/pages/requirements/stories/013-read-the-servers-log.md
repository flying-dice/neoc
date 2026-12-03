---
type: story
importance: "Should have"
---

# Read the server's log

As a person using VOS, I want to read the end of the server's log, so that I can see whether anyone is reaching a site and why a request failed.

## Acceptance criteria

- Log shows the end of the server's log in a monospaced, selectable card.
- While the server runs, the log refreshes without action.
- With no server, Log says "The server has no container. It writes here once a site is on."
- A failed read shows a warning with Retry, and the last text stays.
- When Docker is not reachable, Log says so and offers Open Settings.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Say what is wrong, and offer one way to try again](../decisions/006-say-what-is-wrong-and-offer-try-again.md)
- Decision: [Docker being unreachable never hides a person's sites](../decisions/012-docker-unreachable-never-hides-sites.md)
