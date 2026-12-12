---
type: story
importance: "Must have"
---

# Deploy as a zip, a tarball or a single file

As an app developer, I want to deploy a folder, a `.zip`, a `.tar.gz` or one bundle file, so that I can ship the app in whatever form my build produces.

## Acceptance criteria

- The same app deployed as a folder, a `.zip`, a `.tar.gz` or a bundle file gives the same live app.
- A package over 64 MiB, over 32 MiB of files, over 2,000 entries, or that is not a readable archive is refused with the limit it broke.
- Links and hidden files and folders (dot-files, `node_modules`, `__MACOSX`) are never part of the app: they are left out without an error.
- Only Luau modules (`.luau`, `.lua`) and files under `public/` are kept, and one revision's kept files may weigh 8 MiB together; more is refused with `the bundle exceeds 8 MiB`. A kept file that is not UTF-8 text is left out, and the command line says which.
- A native library (`.so`, `.dylib`, `.dll`) in a package is refused with a message that an app's package carries none and that NeoCloud loads native modules only once an app carries them in its `.app.ntar` ([NEOC-768](https://flying-dice.atlassian.net/browse/NEOC-768); [decision 040](../decisions/040-native-modules-travel-only-in-an-apps-ntar.md)).
- The CLI, the API and a catalog release accept all four forms under the same limits; the console Deployments page accepts the file forms; MCP and the console code editor send the app’s files as JSON under the 8 MiB limit.

**Status today:** criteria 1, 2, 3, 4, 5, 6 met (criterion 5's message changed when a node stopped installing native modules from its `LUA_CPATH`, NEOC-728; criterion 4: the CLI prints `skipped <path>: only text files can be deployed`; a package deployed through the API answers with `skipped`, the paths left out; MCP and the editor send text).

Evidence from the code: (2) links and hidden files are left out, not refused (next criterion). (3) corrects the README's "no links, no hidden files", which reads as a refusal. (6) the earlier wording had every surface accept every form; MCP and the code editor do not take a package. A package manifest declares required modules in `apis`. Grant decisions come from the operator request.

## Notes

One implementation shared with neoc: [Share one implementation with neoc](../decisions/021-share-one-implementation-with-neoc.md).

One implementation shared with neoc: [Share one implementation with neoc](../decisions/021-share-one-implementation-with-neoc.md); the package rules are specified in the [neoc requirements](../../../neoc/requirements/index.md).

How the limits fit together (this answers the former question about 64 MiB against 8 MiB): 64 MiB is the most an uploaded archive, or a release's downloaded archive, may weigh, and 32 MiB the most its files may weigh before anything is filtered. After filtering, the Luau and `public/` text that becomes a revision may weigh 8 MiB. A request body to an app is capped at 8 MiB as well.

## Related

- Design: [The app manifest (neocloud.json)](../designs/001-manifest.md)
- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
