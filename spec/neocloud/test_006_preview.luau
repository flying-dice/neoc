--!nocheck
-- Story 006: Preview a revision before it is live (port of test_006_preview.py).

local helpers = require("./helpers")

local STORY = { "neocloud", "006" }
local HTTP, echo_app = helpers.HTTP, helpers.echo_app

return function(spec)
	spec.test("a revision serves at its own url while the live one keeps the app url", { story = STORY, ac = 1 }, function(t)
		-- `/apps/<app>@<revision>/` serves that revision while the live revision keeps serving `/apps/<app>/` (and the
		-- `<revision>.<app>.<domain>` host form).
		local node = t.node()
		local app = node:unique("prev")
		local old = node:deploy(app, { ["main.luau"] = echo_app("old") }, { apis = HTTP }).data.revision
		local new = node:deploy(app, { ["main.luau"] = echo_app("new") }, { apis = HTTP }).data.revision
		node:post(`/api/apps/{app}/rollback`, { revision = old })
		spec.ok(node:wait_app(app, function(r)
			return r.data == "old"
		end))
		spec.eq(node:app(`{app}@{new}`).data, "new")
		local by_host = node:request("GET", "/", { token = false, headers = { host = `{new}.{app}.localhost` } })
		spec.eq(by_host.data, "new")
		spec.eq(node:app(app).data, "old")
		spec.eq(node:app(`{app}@{new}`).headers["x-neocloud-revision"], new)
	end)

	spec.test("a preview of a revision that does not exist is a clear not found", { story = STORY, ac = 2 }, function(t)
		-- A preview of a revision that does not exist answers a clear not-found.
		local node = t.node()
		local app = node:unique("prev")
		node:deploy(app, { ["main.luau"] = echo_app() }, { apis = HTTP })
		local r = node:app(`{app}@0123456789abcdef`)
		spec.ok(r.status == 404 and spec.contains(r.error, "no such deployment"), r)
		r = node:app(`{app}@not-hex`)
		spec.eq(r.status, 404, r)
	end)
end
