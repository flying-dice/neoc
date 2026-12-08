# Types for a NeoCloud app

A NeoCloud app runs on neoc's engine. The `@neoc/*` modules a node offers it have the same types as under `neoc run`, so `neoc types` in the app's folder gives your editor those ([the neoc guide](neoc.md)). NeoCloud's own `neocloud:*` resources (`neocloud:http`, `neocloud:sql`) are not in that set yet. Treat them as untyped until they are.
