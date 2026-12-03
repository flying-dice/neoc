---
type: story
importance: "Must have"
---

# Browse and add projects in the console

As an operator, I want a Projects screen with a card per app, so that I see everything at a glance and can add apps.

## Acceptance criteria

- Projects shows the cluster's nodes and a card per app with its live revision, what it holds and any newer or held release.
- Add from releases and New from template are on the screen.
- Opening a card shows that app's pages.
- Projects can be searched by name.

**Status today:** criteria 1, 2, 3, 4 met.

Evidence from the code: (1) a card is Live or Draft, shows its source, a `sync failed` flag, an update badge, `N modules to grant` and `<tag> needs approval`. (3) the card also links to Code, Data, Logs and opens the app.

## Notes

The console polls the nodes every 3 s and the projects every 5 s.

## Related

- Design: [Console: Projects](../designs/003-console-projects.md)
