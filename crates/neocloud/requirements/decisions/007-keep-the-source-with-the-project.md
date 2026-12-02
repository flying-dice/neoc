---
type: decision
decided_on: 2026-12-02
---

# Keep the source with the project

The source (host, repository, token) belongs to the app's project and is entered in the dashboard. There are no platform-wide connections and no node flags for sources. The code has one node setting for releases, the poll interval (`--source-poll-secs`, 60 s), and a fixed list of host kinds (GitHub, GitLab).

## Rationale

A token serves only its own app and never follows an app to another host; the node needs no configuration to start installing apps.

## Related

- Story: [Add an app from releases](../stories/015-add-an-app-from-releases.md)
- Story: [Change an app's source](../stories/019-change-an-app-s-source.md)
- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
