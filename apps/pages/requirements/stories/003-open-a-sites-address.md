---
type: story
importance: "Must have"
---

# Open a site's address

As a person using VOS, I want to open a site from the window, so that I can check it without typing its address.

## Acceptance criteria

- A site's detail lists every address as a row: "machine:port" when it has its own port, then each hostname.
- A hostname address carries the shared port, and leaves it out when it is 80.
- Choosing an address opens it in the browser over http.
- A site with no addresses cannot exist (see the story to add a site), so the list is never empty.
- When the site is off, the footer says addresses work once the site is on.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [One shared port for hostnames](../decisions/003-one-shared-port-for-hostnames.md)
- Decision: [A site needs a port, a hostname or both](../decisions/004-a-site-needs-a-port-a-hostname-or-both.md)
