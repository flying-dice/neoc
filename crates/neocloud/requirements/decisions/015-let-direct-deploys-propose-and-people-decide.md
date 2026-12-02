---
type: decision
decided_on: 2026-12-02
---

# Let direct deploys propose and people decide

On a direct deploy (CLI, API, MCP, console editor) the manifest proposes modules and the Environment page decides. Modules are added and removed through a searchable add-module dialog, not a long list.

## Rationale

The same authority rule as catalog installs, with a way for a developer to opt in with `--grant-declared`.

## Related

- Story: [Decide on modules when I deploy directly](../stories/013-decide-on-modules-when-i-deploy-directly.md)
- Story: [Review and change an app's modules on the Environment page](../stories/012-review-and-change-an-app-s-modules-on-the-environment-page.md)
- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
