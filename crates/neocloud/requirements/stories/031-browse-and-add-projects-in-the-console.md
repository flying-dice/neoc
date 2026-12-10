---
type: story
importance: "Must have"
---

# Browse and add projects in the console

As an operator, I want a Projects screen with a card per app, so that I see everything at a glance and can add apps.

## Acceptance criteria

- Projects shows the cluster's nodes and a card per app with its live revision, what it holds and any newer or held release.
- An Add project button at the top right of the Projects toolbar opens a dialog that first asks how to add the project: from GitHub Releases, from GitLab Releases, or from a template. Choosing one shows only that form, and Back returns to the choice while preserving non-secret form fields.
- Opening a card shows that app's pages.
- Projects can be searched by name.
- In the Add project dialog, Escape, Cancel or the close button closes it and returns focus to Add project, except while an add is in progress: then it stays open and cannot be sent twice. A failed add keeps the form open with what was typed and the failure, so it can be corrected and sent again. Opening the dialog again starts at the choice, with no earlier failure or token.
- The grid holds only project cards. With no projects, Projects says so and points to Add project; a search that matches none says so.

**Status today:** criteria 1–6 met. The [Projects browser checks](../../../../spec/neocloud/ui/test_031_projects.py) cover source choice, focus and dismissal, failed creation and retry, and the cards-only empty state. A browser check with an intentionally delayed request also confirmed that the dialog stays open and does not submit twice.

Evidence from the code: (1) a card is Live or Draft, shows its source, a `sync failed` flag, an update badge, `N modules to grant` and `<tag> needs approval`. (3) the card also links to Code, Data, Logs and opens the app.

## Notes

The console polls the nodes every 3 s and the projects every 5 s.

## Related

- Design: [Console: Projects](../designs/003-console-projects.md)
