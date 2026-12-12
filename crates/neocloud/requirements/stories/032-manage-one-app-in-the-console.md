---
type: story
importance: "Should have"
---

# Manage one app in the console

As an app developer, I want pages for an app's overview, code, deployments, environment, key-value, SQL, queues and logs, so that I can run it without the command line.

## Acceptance criteria

- Overview has a request runner that calls the app and shows the response.
- The code editor deploys and shows the resulting revision.
- Deployments lists revisions with Preview and Rollback.
- Environment holds variables, secrets and modules; Key-value browses namespaces; SQL runs a statement; Queues shows dead letters and Redrive; Logs is live.
- Releases (for an app installed from releases) shows its source, webhook and releases; for any other app it says the app is deployed directly.

- Deployments lets me select a package for the open app, review the filename and revision label, and explicitly deploy it. It shows the new live revision or the rejection, including skipped files and modules still pending a grant.

**Status today:** criteria 1, 2, 3, 4, 5 met.

Evidence from the code: (1) it calls the live revision on the node serving the console; the response body shown is cut at 64 KiB. (2) a deploy that leaves modules pending says so and offers to grant them. (3) Rollback is labelled Make live. (4) Key-value is read-only: it lists and shows values, with no put or delete.

## Notes

The pages are grouped Build (Overview, Code, Deployments, Releases, Environment), Data (Key-value, SQL) and Activity (Queues, Logs). They poll between 1 s and 10 s. See [Console: an app's pages](../designs/007-console-app-pages.md).

## Related

- Design: [Console: Projects](../designs/003-console-projects.md)
- Design: [Console: Environment modules](../designs/005-console-environment-modules.md)
- Design: [Console: Releases and a held release](../designs/004-console-releases.md)
- Design: [Console: an app's pages](../designs/007-console-app-pages.md)
