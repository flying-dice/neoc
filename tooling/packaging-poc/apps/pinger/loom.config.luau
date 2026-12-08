return {
	package = { name = "pinger", version = "1.0.0", dependencies = {} },
	neoc = { runtime = "0.3.0", entry = "main.luau", allow = { "@neocloud/http" }, targets = { "linux_x64" } },
}
