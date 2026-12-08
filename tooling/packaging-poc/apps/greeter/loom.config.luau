return {
	package = { name = "greeter", version = "1.0.0", dependencies = {} },
	neoc = { runtime = "0.3.0", entry = "main.luau", allow = {}, targets = { "linux_x64", "macos_arm64", "windows_x64" } },
}
