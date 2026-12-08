--!nocheck
-- Story 007: Roll back to an earlier revision (port of test_007_rollback.py).

local helpers = require("./helpers")
local proc = require("../harness/proc")

local STORY = { "neocloud", "007" }
local HTTP, echo_app, same, until_ = helpers.HTTP, helpers.echo_app, helpers.same, helpers.until_

local KV_APP = 'require("neocloud:http")\nrequire("neocloud:kv")\nrequire("neocloud:http").on_request(function() return "%s" end)\n'
-- requires `@neoc/time` with its scope in another case, and declares only `neocloud:http`
local TIME_APP = 'local time = require("@Neoc/time")\nrequire("neocloud:http").on_request(function() return "%s" end)\n'

local function two(node: any, label_a: string?, label_b: string?): (string, string, string)
	local la, lb = label_a or "a", label_b or "b"
	local app = node:unique("undo")
	local a = node:deploy(app, { ["main.luau"] = echo_app(la) }, { apis = HTTP, label = la }).data.revision
	local b = node:deploy(app, { ["main.luau"] = echo_app(lb) }, { apis = HTTP, label = lb }).data.revision
	return app, a, b
end

local function held_setup(node: any): (string, string, string)
	local app = node:unique("held")
	local a = node:deploy(app, { ["main.luau"] = string.format(KV_APP, "A") }, { apis = { "neocloud:http", "neocloud:kv" } }).data.revision
	local b = node:deploy(app, { ["main.luau"] = echo_app("B") }, { apis = HTTP }).data.revision
	local revoked = node:delete(`/api/apps/{app}/grants/neocloud:kv`)
	assert(revoked.status == 200, tostring(revoked))
	return app, a, b
end

local function revisions(node: any, app: string): any
	return node:get(`/api/apps/{app}/deployments`).data.revisions
end

--- A log line matching either order of two Lua patterns (python: a regex `x.*y|y.*x`).
local function either(p1: string, p2: string): (string) -> boolean
	return function(m)
		return string.find(m, p1) ~= nil or string.find(m, p2) ~= nil
	end
end

return function(spec)
	spec.test("cli rollback makes the revision live on every node within a second", { story = STORY, ac = 1 }, function(t)
		-- `neocloud rollback <app> <revision>` makes that revision live on every node within 1 second.
		local node, node_b = t.node(), t.node_b()
		local app, a = two(node)
		for _, n in { node, node_b } do
			spec.ok(n:wait_app(app, function(r)
				return r.data == "b"
			end))
		end
		local r = node:cli({ "rollback", app, a })
		spec.eq(r.returncode, 0, r.stderr)
		local began = proc.clock()
		for _, n in { node, node_b } do
			spec.ok(
				until_(function()
					return n:app(app).data == "a"
				end, 3, 0.05),
				n.name
			)
		end
		spec.ok(proc.clock() - began <= 1.0, string.format("took %.2f s", proc.clock() - began))
		spec.eq(node:get("/api/apps").data.apps[app], a)
	end)

	spec.test("an unknown revision is not found", { story = STORY, ac = 1 }, function(t)
		-- ...the full revision id is needed; an unknown one answers `no such revision`.
		local node = t.node()
		local app = two(node)
		local r = node:post(`/api/apps/{app}/rollback`, { revision = "nope" })
		spec.ok(r.status == 404 and spec.contains(r.error, "no such revision"), r)
		spec.ne(node:cli({ "rollback", app, "nope" }).returncode, 0)
	end)

	spec.test("rolling back makes no new revision and fetches nothing", { story = STORY, ac = 2 }, function(t)
		-- Rolling back does not download or rebuild anything: no new revision is made.
		local node = t.node()
		local app, a = two(node)
		local before = {}
		for _, r in revisions(node, app) do
			table.insert(before, r.id)
		end
		spec.eq(node:post(`/api/apps/{app}/rollback`, { revision = a }).status, 200)
		local after = revisions(node, app)
		local ids, active = {}, {}
		for _, r in after do
			table.insert(ids, r.id)
			if r.active then
				table.insert(active, r.id)
			end
		end
		spec.eq(ids, before)
		spec.eq(active, { a })
	end)

	spec.test("a rollback needing a revoked module is held until accepted", { story = STORY, ac = 3 }, function(t)
		-- A rollback to a revision that needs a module the app is no longer granted is held for approval like a release:
		-- the live version keeps running until a person accepts it.
		local node = t.node()
		local app, a, b = held_setup(node)
		local r = node:post(`/api/apps/{app}/rollback`, { revision = a })
		spec.ok(r.status == 200 and r.data.held == true and same(r.data.extra, { "neocloud:kv" }), r)
		spec.eq(node:app(app).data, "B")
		local held = {}
		for _, x in revisions(node, app) do
			held[x.id] = x
		end
		spec.ok(same(held[a].held, { "neocloud:kv" }) and held[b].active == true, held)
		spec.ok(node:wait_log(app, "rollback to .* waits for approval", nil, { level = "warn" }))
		local ok = node:post(`/api/apps/{app}/rollback`, { revision = a, accept = true })
		spec.ok(ok.status == 200 and ok.data.held == false, ok)
		spec.ok(node:wait_app(app, function(x)
			return x.data == "A"
		end))
		spec.has(node:grants(app).granted, "neocloud:kv")
	end)

	spec.test("a module required in another case is needed by the revision it is in", { story = STORY, ac = 3 }, function(t)
		-- ...a revision needs what its code requires, named as it loads: `require("@Neoc/time")` needs `@neoc/time`, even
		-- when the revision does not declare it, so a rollback to it after `@neoc/time` is revoked is held too.
		local node = t.node()
		local app = node:unique("cased")
		node:deploy(app, { ["main.luau"] = echo_app("B") }, { apis = HTTP })
		spec.eq(node:post(`/api/apps/{app}/grants/%40neoc%2Ftime`).status, 200)
		local a = node:deploy(app, { ["main.luau"] = string.format(TIME_APP, "A") }, { apis = HTTP }).data.revision
		spec.ok(
			node:wait_app(app, function(r)
				return r.data == "A"
			end),
			"a granted module loads whatever the case of its scope"
		)
		node:deploy(app, { ["main.luau"] = echo_app("C") }, { apis = HTTP })
		spec.ok(node:wait_app(app, function(r)
			return r.data == "C"
		end))
		spec.eq(node:delete(`/api/apps/{app}/grants/%40neoc%2Ftime`).status, 200)
		local r = node:post(`/api/apps/{app}/rollback`, { revision = a })
		spec.ok(r.status == 200 and r.data.held == true and same(r.data.extra, { "@neoc/time" }), r)
		spec.eq(node:app(app).data, "C")
	end)

	spec.test("the cli accepts a held rollback with a flag", { story = STORY, ac = 3 }, function(t)
		-- ...accepting (`neocloud rollback --accept`) grants those modules and rolls back.
		local node = t.node()
		local app, a = held_setup(node)
		local first = node:cli({ "rollback", app, a })
		spec.eq(node:app(app).data, "B", first)
		local accepted = node:cli({ "rollback", app, a, "--accept" })
		spec.eq(accepted.returncode, 0, accepted.stderr)
		spec.ok(node:wait_app(app, function(r)
			return r.data == "A"
		end))
	end)

	spec.test("a held rollback is dropped by a later deploy or rollback", { story = STORY, ac = 3 }, function(t)
		-- ...any later deploy or rollback drops the held one.
		local node = t.node()
		local app, a = held_setup(node)
		node:post(`/api/apps/{app}/rollback`, { revision = a })
		node:deploy(app, { ["main.luau"] = echo_app("C") }, { apis = HTTP })
		local revs = revisions(node, app)
		for _, r in revs do
			spec.eq(r.held, nil, revs)
		end
	end)

	spec.test("the log records who rolled back and to which revision", { story = STORY, ac = 4 }, function(t)
		-- The log records who or what rolled back and to which revision (`console`, `cli` or `mcp`).
		local node = t.node()
		local app, a, b = two(node)
		local a8, b8 = string.sub(a, 1, 8), string.sub(b, 1, 8)
		node:cli({ "rollback", app, a })
		spec.ok(node:wait_log(app, either(`rolled back to {a8}.*cli`, `cli.*{a8}`)), node:log_text(app))
		node:mcp("rollback_app", { app = app, revision = b })
		spec.ok(node:wait_log(app, either(`mcp.*{b8}`, `{b8}.*mcp`)), node:log_text(app))
		node:post(`/api/apps/{app}/rollback`, { revision = a })
		spec.ok(node:wait_log(app, either(`console.*{a8}`, `{a8}.*console`)), node:log_text(app))
	end)
end
