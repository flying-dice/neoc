---
type: story
importance: "Should have"
---

# Develop with a local node that redeploys on save

As an app developer, I want `neocloud dev` to run a node and watch my app folders, so that I can edit and see the result in my browser.

## Acceptance criteria

- `neocloud dev <dir>…` starts a node with an embedded database in `./.neocloud`, deploys each folder and prints each app's URL.
- Saving a file redeploys that app within 2 seconds.
- The apps' logs stream into the terminal.
- Everything the app declares is granted in this mode, and the output says so.

**Status today:** criteria 1, 2, 3, 4 met (criterion 4: the grants are made and recorded as granted by `dev`, and every deploy prints `granted (dev mode grants what the app declares): <modules>`).

Evidence from the code: (1) with no folder it deploys the current folder when it holds a `main.luau`. (2) redeploys follow a 150 ms pause after the last write.

## Notes

`dev` names its node `local`, prints the console and MCP addresses, and keeps the node's own log to warnings.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
