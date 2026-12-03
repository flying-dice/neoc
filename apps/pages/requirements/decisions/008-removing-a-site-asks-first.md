---
type: decision
decided_on: 2026-11-30
---

# Removing a site asks first and never touches its folder

Remove Site asks with an alert, and removing deletes only the site from the app.

## Rationale

Removing is the one action that cannot be undone from the window; the folder is safe, but the name, port and hostnames must be typed again. An alert whose button is red follows the styleguide for a destructive confirmation. This is a deliberate difference from a window where Remove has no confirmation. Judgement.

## Related

- Story: [Remove a site](../stories/007-remove-a-site.md)
- Story: [Remove a site as an agent](../stories/018-remove-a-site-as-an-agent.md)
- Design: [Pages window](../designs/002-pages-window.md)
