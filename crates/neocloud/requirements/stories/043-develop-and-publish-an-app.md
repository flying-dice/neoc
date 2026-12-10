---
type: story
importance: "Should have"
---

# Develop and publish an app

As a neocloud app author, I want to start from a template, develop locally with `neocloud dev` and publish an installable release, so that I can iterate quickly and share the app.

## Acceptance criteria

- In a new `neocloud init` app directory, `neocloud dev` starts a node, serves the app and redeploys it when a file is saved.
- The app can be published using the existing release archive flow. A neocloud operator can install the published version by name through the install story.

The Gherkin checks what the platform serves from the starter template. The [CLI scenario](../../../../spec/neocloud/test_043_develop_and_publish_an_app.luau) scaffolds the app and verifies redeploy on save. The published named-install check depends on [story 041](041-install-by-name.md).

## Related

- [Develop with a local node that redeploys on save](008-develop-with-a-local-node-that-redeploys-on-save.md)
- [Start an app from a template](009-start-an-app-from-a-template.md)
- [Install apps from release archives](../decisions/009-install-from-release-archives.md)
