-- A package: pure Luau. It depends on fast_hash under its own alias, `fh` (an alias may differ from the package's
-- name), and ships no binaries.
return {
	package = {
		name = "hashkit",
		version = "1.0.0",
		dependencies = {
			fh = {
				name = "fast_hash",
				rev = "v0.1.0",
				source = "http://127.0.0.1:8765/artifacts/flying-dice/fast_hash",
				sourceKind = "github",
			},
		},
	},
}
