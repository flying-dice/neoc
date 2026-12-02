---
type: story
importance: "Must have"
---

# Review and change an app's modules on the Environment page

As an operator, I want to see what an app declares and has been granted, and to add or remove modules, so that I decide what each app may use.

## Acceptance criteria

- The Environment page lists the app's modules as declared and granted, with any that are declared but pending marked.
- Adding a module opens a dialog with a search box and the offered modules grouped (Platform, Standard, Library, Vendor, Native).
- Typing in the search box narrows the list by words in a module's name or summary; the dialog lists only modules the app does not have yet.
- Removing a module asks for confirmation naming the app and the module.
- The page never shows one long unfiltered list of every module.
- The Environment page shows, per app, the history of changes to its modules with who or what made each (`mcp`, `console`, `cli`, `dev`, `install`).
- Arrow keys move through the dialog's results, Enter adds the highlighted module and closes it, Escape closes it.

**Status today:** criteria 1, 2, 3, 5, 7 met; criterion 4 not met (the trash button revokes at once); criterion 6 not met (decided by the user on 2026-12-02; the page shows what is granted and pending, not who granted it or when).

Evidence from the code: (1) pending ones sit under a notice with Grant requested modules. (2) the earlier wording named the first group NeoCloud. (3) corrects the earlier "a module already granted is shown as such".

## Notes

Changes take effect on every node at once. Variables (saving deploys a new revision with the same code) and secrets (write-only, applied without a new revision) are on the same page.

## Related

- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
