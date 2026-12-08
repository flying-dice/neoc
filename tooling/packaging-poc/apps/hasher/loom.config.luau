-- One project manifest. Loom reads `package`; NeoC reads `neoc`. Nothing says which runtime it is for.
return {
	package = {
		name = "hasher",
		version = "1.0.0",
		dependencies = {
			hashes = { -- the app's alias for hashkit: an alias may differ from the package's name
				name = "hashkit",
				rev = "v1.0.0",
				source = "http://127.0.0.1:8765/artifacts/flying-dice/hashkit",
				sourceKind = "github",
			},
		},
	},
	neoc = {
		runtime = "0.3.0",
		entry = "main.luau",
		allow = { "fast_hash" },
		targets = { "linux_x64", "macos_arm64", "windows_x64" },
	},
}
