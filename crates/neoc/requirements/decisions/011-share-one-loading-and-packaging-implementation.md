---
type: decision
decided_on: 2026-12-02
---

# Share one implementation of loading and packaging with NeoCloud

Module loading and packaging are implemented once and used by both neoc and NeoCloud. This is an engineering principle (DRY), not a user outcome.

## Rationale

Two implementations would drift, and a package that runs under one would behave differently under the other. Where the two products must differ (who grants modules, whether native files may be carried) the difference is a policy of the host, not a second implementation.

## Related

- Story: [Run an app from a folder, a zip or a tar.gz](../stories/007-run-an-app-from-a-folder-or-archive.md)
- Story: [Ship an app as one bundle file](../stories/014-ship-an-app-as-one-bundle-file.md)
- Story: [Embed the runtime with my own policy and source](../stories/019-embed-the-runtime.md)
- Design: [Packages, bundles and compiled executables](../designs/005-package-bundle-and-compile.md)
