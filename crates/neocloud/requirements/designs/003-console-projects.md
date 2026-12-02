---
type: design
---

# Console: Projects

## UX mockup

First sketch to settle intent; it is not the prototyped design.

```text
+------------------------------------------------------------------------------+
| (sidebar) Projects | Cluster | Adapters          Projects      [key] [gear]  |
+------------------------------------------------------------------------------+
|  NeoCloud   Hot-deploy Luau apps onto the neoc VM ...                         |
|  [node-a healthy] [node-b healthy] [node-c missing]                           |
|                                                                               |
|  Projects (3)                                    [ Search projects          ] |
|  +-----------------+ +-----------------+ +-----------------+                  |
|  | notes      Live | | hello      Live | | desktop   Draft |                  |
|  | github acme/apps| | deployed 2m ago | | Not deployed yet|                  |
|  | [1.3.0 update]  | | [2 modules to   | | [1.4.0 needs    |                  |
|  | KV SQL Queue    | |   grant]        | |   approval]     |                  |
|  | Code Data Logs >| | Code Data Logs >| | Code Data Logs >|                  |
|  +-----------------+ +-----------------+ +-----------------+                  |
|  + New project (name, template)    + Add from releases (name, host, repo,     |
|                                       token, asset pattern, auto-deploy)      |
+------------------------------------------------------------------------------+
```

- The header shows the node pills (healthy or missing, each linking to Cluster), the search box filters by name, and the console asks for the API token when the node answers 401.
- A card shows the live revision, what the app holds, how it was installed, and a newer or held release.
- Add from releases opens a form with: app name, host (GitHub or GitLab; empty is the public host), repository, token, asset pattern, auto-deploy switch. A bad token or location is reported before anything is stored.
- The empty state offers New from template. Both add forms are dashed cards at the end of the grid; a template also shows the equivalent `neocloud init` command.

## Notes

Needs the prototype stage (see the index Open Questions).

## Related

- Story: [Add an app from releases](../stories/015-add-an-app-from-releases.md)
- Story: [Browse and add projects in the console](../stories/031-browse-and-add-projects-in-the-console.md)
- Story: [Manage one app in the console](../stories/032-manage-one-app-in-the-console.md)
- Decision: [Build the console in Svelte with DarkSpark's look](../decisions/020-build-the-console-in-svelte.md)
