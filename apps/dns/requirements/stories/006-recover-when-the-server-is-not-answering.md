---
type: story
importance: "Must have"
---

# Recover when the server is not answering

As the person who runs my home network, I want to be told when the server is wanted on but is not answering, why, and to be able to try again, so that I do not have to find out from a machine that cannot resolve.

## Acceptance criteria

- When the server is on but not answering, the Overview shows a warning with a title (The server is not running, is running with older settings, or keeps restarting), a reason, and a Retry button.
- The reason is Docker's own words when it gave any (for example that the port is taken), otherwise a fallback: "Its container was made before the last change.", "Its log says why.", "Its container is gone." or "Its container stopped."
- Retry makes the server again and starts it; on success the warning goes and the status says Answering on port N.
- Nothing the person set up is lost or turned off by a refusal.
- No warning shows while the server is off or while a change is in progress.

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Decision: [A Docker refusal is a state, not an error](../decisions/003-a-docker-refusal-is-a-state-not-an-error.md)
