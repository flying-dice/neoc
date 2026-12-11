---
type: decision
decided_on: 2026-12-02
---

# Install apps from release archives and stay out of CI

An archive is the app's directory with `neocloud.json` at its root, made by CI with plain `tar` (or a zip, or a bundle file). NeoCloud is not part of the pipeline. Each app picks its asset by a name pattern, so one repository can publish many apps. Deploying raw source from git was tried and dropped. GitHub and GitLab Releases come first; S3 is next.

A pattern can also select one sealed `.app.ntar` or `.app.ntar.gz` for the node's target. The node admits it under [decision 042](042-admit-a-sealed-app-before-it-runs-and-grant-its-library-by-file-name.md) and uses the same catalog preview and approval decisions as for ordinary archives.

## Rationale

Apps with a build step need an artifact, and CI already knows how to make one.

## Related

- Story: [Add an app from releases](../stories/015-add-an-app-from-releases.md)
- Story: [Keep an app in step with its releases](../stories/016-keep-an-app-in-step-with-its-releases.md)
- Story: [Deploy as a zip, a tarball or a single file](../stories/004-deploy-as-a-zip-a-tarball-or-a-single-file.md)
