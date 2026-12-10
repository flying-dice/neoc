# Extending NeoCloud

To add a built-in capability to the node, apply the platform module template in a development checkout. It includes the Rust module, its catalogue entry and an HTTP scenario that runs the app before and after an operator grants the module. [Built-in module contribution template](../../crates/neocloud/contributor-template/README.md)

To deliver a native library with an individual app, include it in the app's target-specific `.app.ntar`. The node validates the archive before deployment. The operator grants the library by file name for that app. [Native libraries in sealed apps](../native-modules/neocloud.md) · [Journal on sealed archives and library grants](../native-modules/log/2026-12-08-a-sealed-app-carries-its-library-and-the-operator-grants-it.md)
