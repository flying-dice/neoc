# Recover after filesystem errors

A package install can publish its package directories and updated Loom manifest before it replaces the alias configuration. A failure at that last write starts rollback. The Linux qualification returned filesystem errors during both the final rename and its first restorations. Previously the installer stopped at the first failed restore and discarded the saved settings when it exited.

The installer now attempts each remaining restore and names every path that the filesystem still refused. When rollback is incomplete, it prints the staging directory it retained. After correcting the underlying filesystem problem, compare the affected settings file with its `<filename>.original` backup there. Restore the original if the replacement remains, then retry. An already-published package with identical contents can be reused. Keep the recovery directory until the project works again.

The qualification also checks a failed directory cleanup, which can leave an empty `Packages` directory after the settings have been restored. [Linux qualification](../../../crates/neoc/tests/qualification/040-install-filesystem-faults.feature) · [Ordinary install and permission scenarios](../../../crates/neoc/features/040-install-a-package-by-name.feature)
