---
type: story
importance: "Must have"
---

# Publish the default catalog from GitHub

As an operator, I want to install the default desktop, Notes and Calculator from GitHub releases so that anyone can use the same catalog without access to the original GitLab instance.

## Acceptance criteria

- Each app has a public repository under `flying-dice`. A version tag runs GitHub Actions, which validates the package and publishes the versioned app archive as a release asset. Prerelease tags publish as prereleases.
- The archives are installable from GitHub without a token. Each archive has its manifest at the root, with its version set from the tag. All three use the resource URI contract for desktop registration.
- The running local catalog follows the three GitHub sources under the existing app names. The switch preserves current app data, grants and rollback history. GitLab remains available for other catalog sources.
- Future stable GitHub releases are picked up by the local node's poll. Its configured polling interval allows three sources to share GitHub's anonymous API quota.
- The NeoCloud manual lists each app repository and the catalog settings needed to install it.

**Status today:** all criteria are met. The three stable tag workflows built and published their archives. A scratch node installed them without a token and refreshed all three sources by polling. The existing local projects are live from GitHub with their original grants and revisions. The eight existing Notes entries and both desktop registrations remained available. [Default app catalog](../../README.md#default-app-catalog)

## Related

- [Add an app from releases](015-add-an-app-from-releases.md)
- [Keep an app in step with its releases](016-keep-an-app-in-step-with-its-releases.md)
- [Change an app's source](019-change-an-app-s-source.md)
- [Share resources and import them by URI](020-share-a-resource-and-bind-to-another-app-s.md)
