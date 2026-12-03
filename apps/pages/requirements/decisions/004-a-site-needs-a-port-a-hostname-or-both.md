---
type: decision
decided_on: 2026-11-30
---

# A site needs a port, a hostname or both

A site must have at least one way to reach it. The form does not call a blank port or blank hostnames an error; it keeps Add unavailable until one of them is given.

## Rationale

A site with neither would be listed and "on" but unreachable, which looks like a fault. Gating the button, not scolding, follows the field-level validation convention in the styleguide. Judgement.

## Related

- Story: [Open a site's address](../stories/003-open-a-sites-address.md)
- Story: [Add a site](../stories/004-add-a-site.md)
- Story: [Edit a site](../stories/005-edit-a-site.md)
- Design: [Pages window](../designs/002-pages-window.md)
