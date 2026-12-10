# Retry an install in an existing Loom project

A Loom pin such as `https://github.com/Owner/Package.git/` and a named install of `owner/package` identify the same repository. The revision still has to match. A retry can reuse the existing pin and a byte-identical installed package. An edited shared dependency produces a conflict and the project keeps its files.

On Windows, making the alias configuration read-only forced an error after the installer had staged the packages. The installer restored the original configuration, removed the package directory it had created, and succeeded after the file became writable. [CLI regressions](../../../crates/neoc/features/040-install-a-package-by-name.feature)
