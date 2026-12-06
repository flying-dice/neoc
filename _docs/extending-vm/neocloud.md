# Making a native module available to apps

A native extension runs with the node process’s privileges. The operator installs it and the app owner requests access by module name. Keep the binary out of the app release archive. NeoCloud rejects bundled native libraries.

1. Install a compatible library on **every node** that can serve the app. For example, on Linux a file at `/opt/neocloud/native/libhello_native.so` matches `LUA_CPATH='/opt/neocloud/native/lib?.so'`.
2. Set that variable on the node process and start the node with it. The startup scan checks the library and its entry point. Check the Cluster view for nodes missing the module.
3. Add `hello_native` to the app’s `apis` and grant it on the Environment page. The app can now use `local native = require("hello_native")`.

Formats and protocols neoc does not carry, such as TOML or YAML, are native modules too: NeoCloud offers no `vnd:` modules since 2026-12-06.

If a grant works on one node but the app fails to load elsewhere, compare the installed libraries and node logs. Changing an app’s `package.cpath` cannot install a library or create a grant.

[Journal: the vendor modules left neoc](log/2026-12-06-vendor-modules-left-neoc.md) · [Journal: installation and authorization](log/2026-12-04-native-code-has-two-installation-steps.md) · [Operator installation contract](../../crates/neocloud/requirements/stories/014-install-native-modules-on-a-node.md)
