---
type: decision
decided_on: 2026-11-30
---

# Every change rebuilds the server; no site on means no server

Any change that affects what is served rebuilds the server so that it matches the saved sites exactly. When no site is on and servable, the server is removed rather than left idle. The sites are kept.

## Rationale

The person never edits server configuration, so the only way to stay correct is to rebuild from the sites. A removed server costs nothing when nothing is served. The window tells the person while it happens (a spinner, "Restarting" or "Turning off") so a brief gap is not a surprise. Judgement.

## Related

- Story: [See what the server is doing](../stories/001-see-what-the-server-is-doing.md)
- Story: [Add a site](../stories/004-add-a-site.md)
- Story: [Edit a site](../stories/005-edit-a-site.md)
- Story: [Turn a site on or off](../stories/006-turn-a-site-on-or-off.md)
- Story: [Remove a site](../stories/007-remove-a-site.md)
- Story: [Fix a server that is not serving](../stories/009-fix-a-server-that-is-not-serving.md)
- Story: [Set the port for hostnames](../stories/011-set-the-port-for-hostnames.md)
- Story: [Choose which Docker](../stories/012-choose-which-docker.md)
- Design: [Pages window](../designs/002-pages-window.md)
