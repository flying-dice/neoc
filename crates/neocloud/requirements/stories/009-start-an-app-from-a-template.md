---
type: story
importance: "Should have"
---

# Start an app from a template

As an app developer, I want `neocloud init` to write a working app, so that I begin from something that runs.

## Acceptance criteria

- `neocloud init <dir>` writes the hello template; `-t` picks a bundled template by name.
- The written app deploys without changes.
- The templates ship inside the binary, with no network needed.
- A folder that already has files is refused unless `--force` is given, and the folder's name is the app's name.

**Status today:** criteria 1, 2, 3, 4 met.

Evidence from the code: (1) the one template is `hello`; test fixtures live with the spec, not in the binary. (2) `neocloud dev` also grants its modules; `neocloud deploy` leaves them pending until `--grant-declared` or a grant.

## Notes

The console's Add project dialog, choosing From a template, makes an app from a template on the node, and gives it the modules the template's code needs ([Grant a template's modules when it is created](../decisions/030-grant-a-templates-modules-when-it-is-created.md)).

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
- Decision: [Grant a template's modules when it is created](../decisions/030-grant-a-templates-modules-when-it-is-created.md)
