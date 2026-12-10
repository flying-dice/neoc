# Configuration size on reinstall

A compact JSON alias configuration can expand beyond the installer's 256 KiB input limit when it gains indentation. A 230,930-byte project configuration grew to 285,984 bytes after a single install, which caused the next install to refuse it.

The installer now uses compact JSON when indentation would put the result over the limit. If the compact alias file or updated Loom manifest would still be too large, the installer reports the limit and preserves the project files. [Repeat-install and refusal scenarios](../../../crates/neoc/features/040-install-a-package-by-name.feature)
