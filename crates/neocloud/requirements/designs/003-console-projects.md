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
|  Projects (3)                        [ Search projects     ] [+ Add project]  |
|  +-----------------+ +-----------------+ +-----------------+                  |
|  | notes      Live | | hello      Live | | desktop   Draft |                  |
|  | github acme/apps| | deployed 2m ago | | Not deployed yet|                  |
|  | [1.3.0 update]  | | [2 modules to   | | [1.4.0 needs    |                  |
|  | KV SQL Queue    | |   grant]        | |   approval]     |                  |
|  | Code Data Logs >| | Code Data Logs >| | Code Data Logs >|                  |
|  +-----------------+ +-----------------+ +-----------------+                  |
+------------------------------------------------------------------------------+
```

Add project opens a dialog. It first asks how to add the project; choosing a source shows only that source's form.

```text
+------------------------------------------+   +------------------------------------------+
| Add project                          [x] |   | (gh) Add from GitHub Releases        [x] |
| Install an app from the archives its     |   | Installs the archives a repository's     |
| releases publish, or start from a        |   | releases publish. NeoCloud never builds. |
| template and write it here.              |   |                                          |
|                                          |   | App name     [ my-app                ] |
| FROM RELEASE ARCHIVES                    |   | Host         [                      ] |
| [(gh) GitHub Releases                 >] |   |   Empty for github.com, or your own     |
|      github.com or GitHub Enterprise     |   |   host's URL.                           |
| [(gl) GitLab Releases                 >] |   | Repository   [ owner/repo or its URL ] |
|      gitlab.com or your own GitLab       |   | Token (optional) [ ••••••            ] |
| WRITE IT HERE                            |   |   Needed for a private repository ...   |
| [(+) From a template                  >] |   | Asset pattern (optional) [ my-app-*  ] |
|      Create a live app, then edit its    |   | ( ) Manual     ( ) Automatic             |
|      code in the console                 |   |                                          |
|                              [ Cancel ]  |   | (failure, if the last try failed)        |
+------------------------------------------+   | [< Back]           [Cancel] [Connect repository] |
                                               +------------------------------------------+
```

- The header shows the node pills (healthy or missing, each linking to Cluster), the console asks for the API token when the node answers 401, and the Projects toolbar holds the count, the search box (filters by name) and, at the top right, Add project.
- A card shows the live revision, what the app holds, how it was installed, and a newer or held release. The grid holds only cards.
- Empty states sit where the grid would be. With no projects, a panel says there are none and to use Add project; a search with no match says nothing matches; a failure to load says what failed. None of them repeats the Add project button.
- The dialog has a title and a description for each step. Its body scrolls when the window is short.
  - **The choice.** Releases come first, one option per release host the node lists (`GET /api/sources`: GitHub Releases, GitLab Releases); while that list loads, GitHub and GitLab are offered. Then From a template. Each option shows its brand mark, its name and what it reaches.
  - **A release form** (GitHub or GitLab) has the app name, host (empty is the public host; a self-hosted host is given by its URL), repository, optional token (a password field), optional asset pattern and a required Manual or Automatic deployment policy. Every field has a visible label, with the host kind's placeholder as an example and hints under the host, token and asset pattern. Connect repository waits for a name, repository and deployment policy. The policy choices explain when the first eligible release goes live. A bad token or location is reported before anything is stored. On success the app's Releases page opens.
  - **The template form** has the project name, the template and the equivalent `neocloud init` command. Create and open code waits for a name; on success the app's Code page opens.
  - **Moving between steps.** Back returns to the choice, preserves that form’s non-secret draft and clears any token and failure. Escape, Cancel and the close button close the dialog, and focus returns to Add project. While an add is in progress the dialog does not close, Back and Cancel wait, and the submit button is disabled, so nothing is sent twice. A failed add stays in its form with what was typed (the token too) and the failure under the fields. Opening the dialog again starts at the choice with empty forms, no failure and no token.
- This replaces the dashed add cards that sat at the end of the grid: the toolbar is the single entry point for adding projects.

## Notes

Needs the prototype stage (see the index Open Questions).

## Related

- Story: [Add an app from releases](../stories/015-add-an-app-from-releases.md)
- Story: [Browse and add projects in the console](../stories/031-browse-and-add-projects-in-the-console.md)
- Story: [Manage one app in the console](../stories/032-manage-one-app-in-the-console.md)
- Decision: [Build the console in Svelte with DarkSpark's look](../decisions/020-build-the-console-in-svelte.md)
