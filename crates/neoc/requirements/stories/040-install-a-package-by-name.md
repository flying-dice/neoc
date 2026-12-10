---
type: story
importance: "Must have"
---

# Install a package by name

As a neoc developer, I want one command to install a Luau or native package by name, so that I can require it in my project without setting up its alias or fetching files by hand.

## Acceptance criteria

- `neoc install <name>` resolves and installs a released Luau package and its dependencies. The project can require the package and keeps its existing aliases.
- The same command installs a prebuilt native artifact for the current supported target. The loader can use it with an explicit grant. Approvals and the existing Windows native restriction apply.

The first scenarios use FlipbookBatteries v0.9.0 with Lute v1.0.0 from [story 038](038-install-a-published-luau-package.md), and the published Hyper v0.1.1 native fixture. The fixture lookup follows the package-name resolution decision in the [plan](../../../../plans/package-management-and-creation.md#open-decisions).

## Related

- [App archives and native packages](../designs/009-app-archives-and-native-packages.md)
- [Install a published Luau package](038-install-a-published-luau-package.md)
- [Publish a native package](035-publish-a-native-package.md)
