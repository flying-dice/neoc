---
type: decision
decided_on: 2026-12-02
---

# Share one implementation with neoc

Module loading and packaging are one implementation shared by neoc and NeoCloud. This is an engineering principle, not a user story.

## Rationale

Two implementations would drift and the same app would behave differently in each. See the [neoc requirements](../../../neoc/requirements/index.md), in particular its [shared loading and packaging decision](../../../neoc/requirements/decisions/011-share-one-loading-and-packaging-implementation.md).

## Related

- Story: [Deploy as a zip, a tarball or a single file](../stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md)
- Story: [Split an app across files](../stories/010-split-an-app-across-files.md)
