-- A package: pure Luau. It names fast_hash as a dependency and ships no binaries.
return {
	package = {
		name = "hashkit",
		version = "1.0.0",
		dependencies = {
			fast_hash = {
				rev = "v0.1.0",
				source = "http://127.0.0.1:8765/artifacts/flying-dice/fast_hash",
				sourceKind = "github",
			},
		},
	},
}
