---
type: story
importance: "Must have"
---

# Edit a site

As a person using VOS, I want to change a site's name, folder, port or hostnames, so that I can correct it without removing and adding it again.

## Acceptance criteria

- Edit opens the same form with the site's values; Save stays unavailable until something differs.
- A site's own port and hostnames never clash with themselves.
- The same refusals as adding apply, in the same words.
- Saving does not change whether the site is on, and rebuilds the server.
- The site keeps its identity: choosing it again opens the same detail.

## Related

- Design: [Pages window](../designs/002-pages-window.md)
- Decision: [Every change rebuilds the server; no site on means no server](../decisions/002-every-change-rebuilds-the-server.md)
- Decision: [Field errors sit under the form, with the field marked](../decisions/011-field-errors-sit-under-the-form.md)
