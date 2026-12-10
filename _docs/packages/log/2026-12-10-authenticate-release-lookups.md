# Repeated public installs can exhaust GitHub's anonymous API quota

Repeated CI runs installing the pinned FlipbookBatteries and Hyper releases received HTTP 403 with GitHub's rate-limit message while looking up release metadata. The installer stopped before requesting either archive.

For repeated public installs, provide `GH_TOKEN` or `GITHUB_TOKEN` to use the caller's authenticated GitHub API quota. The installer scopes the bearer header to the standard GitHub release API. The file downloads use anonymous requests. [Request and redirect checks](../../../crates/neoc/src/install/source/tests.rs) · [Release mirror scenario](../../../crates/neoc/features/040-install-a-package-by-name.feature)
