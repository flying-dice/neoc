---
type: story
importance: "Must have"
---

# Turn a site on or off

As a person using VOS, I want to switch a site on or off, so that I can stop serving something without losing its setup.

## Acceptance criteria

- A site's switch is in its row and in its detail, labelled with the site's name, and reads On or Off to a screen reader.
- While the change is made the switch is replaced by a spinner, and every other switch and Add Site are unavailable.
- Turning the last site off removes the server; the sites are kept, and the status says "Every site is off".
- Turning a site on again starts the server.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Every change rebuilds the server; no site on means no server](../decisions/002-every-change-rebuilds-the-server.md)
