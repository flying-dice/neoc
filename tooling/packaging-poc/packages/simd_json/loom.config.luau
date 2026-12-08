-- What the module template would add: Loom reads `package`; NeoC reads `native`.
-- `neoc release-native` fills in native.abi and native.binaries (one per target, with checksums) at release time.
return {
	package = {
		name = "simd_json",
		version = "0.1.0",
		dependencies = {},
	},
	native = {
		module = "simd_json",
		alias = "simd_json_native",
	},
}
