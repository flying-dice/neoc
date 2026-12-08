-- A native package: Luau (init.luau) over a native module. Loom reads `package`; NeoC reads `native`.
-- Releasing fills in native.abi and native.binaries (one per target, with checksums) in the published artifact.
return {
	package = {
		name = "fast_hash",
		version = "0.1.0",
		dependencies = {},
	},
	native = {
		module = "fast_hash",
		alias = "fast_hash_native",
	},
}
