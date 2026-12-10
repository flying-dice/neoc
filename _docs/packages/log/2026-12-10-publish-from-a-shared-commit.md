# Publish from the shared commit

A version identifies the commit on the shared branch. Commit generated files you need in the release, including a native crate’s lockfile, declarations and workflow. A local file left out of Git cannot supply a published library or its declarations. A subsequent edit needs a new version. Retrying at the original commit keeps the tag and assets.

The acceptance fixture uses a bare Git repository, publishes twice and compares the tagged revision, then installs its source archive or the runner's compiled native archive in a fresh project. [Author feature](../../../crates/neoc/features/041-author-a-package.feature) · [Release runner](../../../.github/workflows/native-module-release.yml)
