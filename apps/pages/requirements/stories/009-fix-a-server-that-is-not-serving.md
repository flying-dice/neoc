---
type: story
importance: "Must have"
---

# Fix a server that is not serving

As a person using VOS, I want to be told when my sites should be served but are not, so that I can get them back without understanding Docker.

## Acceptance criteria

- When sites should be served and the server is not serving them as configured, a warning appears above the content: "The server is running with older settings", "The server keeps restarting" or "The server is not running".
- The warning gives Docker's own reason when there is one, or a plain fallback ("Its container is gone.", "Its container stopped: exited (137).").
- Try Again rebuilds and starts the server; the warning leaves when it is serving as configured.
- While the server is being rebuilt, every other change (switches, Add, Edit, Remove, Save, Connect) is unavailable.
- When Docker is not reachable the same banner offers Try Again; changes made meanwhile are kept and applied when Docker answers.
- No warning shows when no site is meant to be served, or while the server is being rebuilt.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Say what is wrong, and offer one way to try again](../decisions/006-say-what-is-wrong-and-offer-try-again.md)
- Decision: [Every change rebuilds the server; no site on means no server](../decisions/002-every-change-rebuilds-the-server.md)
