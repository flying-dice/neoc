return {
	package = {
		name = "badnative",
		version = "1.0.0",
		dependencies = {
			fast_hash = { rev = "v0.1.1", source = "http://127.0.0.1:8765/artifacts/flying-dice/fast_hash", sourceKind = "github" },
		},
	},
	neoc = { runtime = "0.3.0", entry = "main.luau", allow = { "fast_hash" }, targets = { "linux_x64", "macos_arm64" } },
}
