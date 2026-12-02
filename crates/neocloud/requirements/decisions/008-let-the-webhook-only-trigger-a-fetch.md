---
type: decision
decided_on: 2026-12-02
---

# Let the webhook only trigger a fetch

Each app has a secret webhook URL under `/api/webhooks`. A delivery only starts a sync; nothing in it is read or trusted, so no per-host signature scheme exists.

## Rationale

Works the same from GitHub, GitLab or a CI `curl`, and a forged delivery can only cause a harmless fetch.

## Related

- Story: [Keep an app in step with its releases](../stories/016-keep-an-app-in-step-with-its-releases.md)
