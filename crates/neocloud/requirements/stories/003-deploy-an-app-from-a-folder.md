---
type: story
importance: "Must have"
---

# Deploy an app from a folder

As an app developer, I want to deploy a directory with `neocloud deploy`, so that my app is live without a build or upload step of my own.

## Acceptance criteria

- `neocloud deploy <dir>` makes the app live and prints the app's URL.
- The deploy is refused, with the reason, when the manifest is invalid, names a module NeoCloud does not offer, or lists a module twice.
- A deploy label can be given and appears on the revision.
- The command works against any node with `--url` and `--token`, or their environment variables.
- The app's name is `app` in the manifest, otherwise the folder's (or file's) name; a name that is not lowercase letters, digits and inner hyphens (48 at most) is refused with what to change.

**Status today:** criteria 1, 2, 3, 4, 5 met.

Evidence from the code: (1) the URL is `<url>/apps/<app>/` on the node or load balancer given with `--url`; the node serves apps on every port it listens on. (4) `--url` defaults to `http://127.0.0.1:8080`.

## Notes

From the code: a deploy of an identical bundle is the same revision (revision ids are a digest of the content), so redeploying unchanged files adds no revision. The node's answer lists the revision, its preview URL, the modules granted and the ones still pending ([Decide on modules when I deploy directly](013-decide-on-modules-when-i-deploy-directly.md)).

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Decision: [Keep every revision, named by its content](../decisions/026-keep-every-revision-named-by-its-content.md)
