---
type: story
importance: "Should have"
---

# Choose which Docker

As a person using VOS, I want to see and change which Docker serves my sites, so that I can use another machine's.

## Acceptance criteria

- Settings says which Docker the server runs on: "This Machine" or the address.
- A field takes an address like tcp://192.168.1.20:2375; Connect is unavailable until it looks like one, and the footer says what is expected when it does not.
- Connecting rebuilds the server on that Docker; Use This Machine returns to this machine.
- The footer explains that the server is one container, removed when no site is on and rebuilt whenever anything changes.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Every change rebuilds the server; no site on means no server](../decisions/002-every-change-rebuilds-the-server.md)
- Decision: [Ask about folders only on this machine's Docker](../decisions/007-ask-about-folders-only-on-this-machines-docker.md)
- Decision: [Settings change only when saved](../decisions/010-settings-change-only-when-saved.md)
