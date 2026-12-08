return {
	package = {
		name = "oldabi",
		version = "1.0.0",
		dependencies = {
			fast_hash = { rev = "v0.1.4", source = "http://127.0.0.1:8765/artifacts/flying-dice/fast_hash", sourceKind = "github" },
		},
	},
	neoc = { runtime = "0.3.0", entry = "main.luau", allow = { "fast_hash" }, targets = { "linux_x64" } },
}
