return {
	package = {
		name = "jsonapp",
		version = "1.0.0",
		dependencies = {
			simd_json = { rev = "v0.1.0", source = "http://127.0.0.1:8765/artifacts/flying-dice/neoc-vnd-simd-json", sourceKind = "github" },
		},
	},
	neoc = { runtime = "0.3.0", entry = "main.luau", allow = { "simd_json" }, targets = { "linux_x64", "linux_arm64", "macos_arm64", "windows_x64" } },
}
