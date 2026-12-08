# Lute modules in an app

A NeoCloud app can load one Lute module, and only part of it: a granted `@lute/crypto` gives `digest` and `hash` (no `secretbox`, no `password`). The platform otherwise offers its own `@neoc/*` and `@neocloud/*` modules (also named `neocloud:*`), and the sandbox denies every other Lute module name ([sandbox tests](../../crates/neocloud/crates/sandbox/tests/lute_modules.rs)). The [neoc guide](neoc.md) covers what differs between Lute and neoc for scripts you run yourself.
