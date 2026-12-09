--!nocheck
-- Stories 012 and 013: the Environment page's data (the screen itself is covered by spec/neocloud/ui), and deciding on
-- modules when deploying directly.

local helpers = require("./helpers")
local proc = require("../harness/proc")

local HTTP, echo_app, manifest, write_tree, same = helpers.HTTP, helpers.echo_app, helpers.manifest, helpers.write_tree, helpers.same

--- `HTTP + extra`.
local function http_plus(...: string): { string }
	local out = table.clone(HTTP)
	for _, m in { ... } do
		table.insert(out, m)
	end
	return out
end

return function(spec)
	spec.test("the grants view lists declared, granted and pending", { story = { "neocloud", "012" }, ac = 1 }, function(t)
		-- The Environment page lists the app's modules as declared and granted, with any that are declared but pending marked.
		local node = t.node()
		local app = node:unique("env")
		node:post(`/api/apps/{app}/deployments`, {
			files = { ["main.luau"] = echo_app() },
			apis = http_plus("@neoc/json", "@neoc/time"),
			grant = HTTP,
		})
		local g = node:grants(app)
		spec.ok(same(g.declared, http_plus("@neoc/json", "@neoc/time")), g)
		spec.ok(same(g.granted, HTTP), g)
		spec.ok(same(g.pending, { "@neoc/json", "@neoc/time" }), g)
	end)

	spec.test("the offered modules are grouped by kind with a summary", { story = { "neocloud", "012" }, ac = 2 }, function(t)
		-- Adding a module opens a dialog with a search box and the offered modules grouped (Platform, neoc, Lute, Native: neoc's
		-- built-in `@neoc/*` modules are one group): the view carries each offered module's kind and summary.
		local node = t.node()
		local app = node:unique("env")
		node:deploy(app)
		local offered = node:grants(app).offered
		local kinds: { [string]: boolean } = {}
		for _, o in offered do
			kinds[o.kind] = true
		end
		spec.eq(kinds, { platform = true, neoc = true, lute = true })
		for _, o in offered do
			local summary = o.summary ~= nil and o.summary ~= ""
			local prefixed = if o.kind == "platform"
				then spec.startswith(o.module, "neocloud:")
				elseif o.kind == "lute" then spec.startswith(o.module, "@lute/")
				else spec.startswith(o.module, "@neoc/")
			spec.ok(summary and prefixed, o)
		end
	end)

	spec.test("the native group offers nothing, even on a node whose LUA_CPATH names a library", { story = { "neocloud", "012" }, ac = 2 }, function(t)
		-- ...Native: no native module is offered until an app carries its own in its `.app.ntar` (NEOC-768); a node's
		-- `LUA_CPATH` no longer installs one (decision 040).
		local native_node = t.native_node()
		local app = native_node:unique("env")
		native_node:deploy(app)
		local natives = {}
		for _, o in native_node:grants(app).offered do
			if o.kind == "native" then
				table.insert(natives, o.module)
			end
		end
		spec.eq(natives, {})
	end)

	spec.test("the history of module changes names who made each", { story = { "neocloud", "012" }, ac = 6 }, function(t)
		-- The Environment page shows, per app, the history of changes to its modules with who or what made each.
		local node = t.node()
		local app = node:unique("hist")
		node:deploy(app)
		node:post(`/api/apps/{app}/grants/%40neoc%2Fjson?by=cli`)
		node:post(`/api/apps/{app}/grants/%40neoc%2Fcsv?by=dev`)
		node:mcp("grant_module", { app = app, module = "@neoc/time" })
		node:delete(`/api/apps/{app}/grants/%40neoc%2Fjson`)
		local h = node:history(app)
		spec.ok(h[1].module == "@neoc/json" and h[1].action == "revoked" and h[1].by == "console" and type(h[1].at) == "number", h[1])
		local by: { [string]: string } = {}
		for _, e in h do
			by[`{e.module}|{e.action}`] = e.by
		end
		spec.ok(by["@neoc/json|granted"] == "cli" and by["@neoc/csv|granted"] == "dev" and by["@neoc/time|granted"] == "mcp", by)
		spec.eq(node:mcp("grant_history", { app = app }).history[1].by, "console")
		spec.eq(node:get(`/api/apps/ghost-{app}/grants-history`).status, 404)
	end)

	-- -- story 013 -----------------------------------------------------------------------------------------------------

	spec.test("a direct deploy reports granted and pending", { story = { "neocloud", "013" }, ac = 1 }, function(t)
		-- A direct deploy reports which declared modules were granted and which are pending.
		local node = t.node()
		local app = node:unique("report")
		local r = node:post(`/api/apps/{app}/deployments`, { files = { ["main.luau"] = echo_app() }, apis = http_plus("@neoc/json"), grant = HTTP })
		spec.ok(r.status == 201 and spec.same(r.data.granted, HTTP) and spec.same(r.data.pending, { "@neoc/json" }), r.data)
		local cli_app = write_tree(`{node.root}/{node:unique("cliapp")}`, {
			["main.luau"] = echo_app(),
			["neocloud.json"] = manifest({ apis = http_plus("@neoc/json") }),
		})
		local out = node:cli({ "deploy", cli_app })
		spec.ok(spec.contains(out.stdout, "declares modules that aren't granted") and spec.contains(out.stdout, "@neoc/json"), out.stdout)
	end)

	spec.test("without a grant request declared modules stay pending and the app runs without them", { story = { "neocloud", "013" }, ac = 2 }, function(t)
		-- Without a grant request, newly declared modules stay pending and the app runs without them (the revision goes
		-- live; the app fails at the first `require` of a module it was not granted).
		local node = t.node()
		local app = node:unique("nogrant")
		local ok = node:deploy(app, { ["main.luau"] = echo_app("fine") }, { apis = HTTP, grant = false })
		spec.ok(ok.status == 201 and spec.same(ok.data.pending, HTTP), ok)
		spec.eq(node:get("/api/apps").data.apps[app], ok.data.revision, "the revision is live")
		spec.ok(node:app(app).status >= 500, "the app needs neocloud:http, which is pending")
		local needle = `neocloud:http isn't granted to {app}`
		spec.ok(
			node:wait_log(app, function(m)
				return spec.contains(m, needle)
			end, nil, { level = "error" }),
			needle
		)
	end)

	spec.test("grant-declared grants everything the manifest declares", { story = { "neocloud", "013" }, ac = 3 }, function(t)
		-- `neocloud deploy --grant-declared` grants everything the manifest declares.
		local node = t.node()
		local name = node:unique("gd")
		local d = write_tree(`{node.root}/{name}`, {
			["main.luau"] = echo_app(),
			["neocloud.json"] = manifest({ apis = http_plus("@neoc/json", "@neoc/time") }),
		})
		spec.eq(node:cli({ "deploy", d, "--grant-declared" }).returncode, 0)
		spec.ok(same(node:grants(name).granted, http_plus("@neoc/json", "@neoc/time")), node:grants(name))
		spec.eq(node:grants(name).pending, {})
	end)

	for _, case in { { "y", true }, { "n", false } } do
		local answer, granted = case[1], case[2]
		spec.test(`on a terminal without the flag the command asks [{answer}-{granted}]`, { story = { "neocloud", "013" }, ac = 3, tags = { "pty" } }, function(t)
			-- ...on a terminal without it, the command asks.
			local node = t.node()
			local name = node:unique("ask")
			local d = write_tree(`{node.root}/{name}`, {
				["main.luau"] = echo_app(),
				["neocloud.json"] = manifest({ apis = http_plus("@neoc/json") }),
			})
			-- the answer is typed ahead: the terminal holds it until the command reads its prompt
			local c = proc.tty({ node.binary, "deploy", d, "--url", node.url }, { env = helpers.clean_env(), typed = { answer }, timeout = 60 })
			spec.has(c.stdout, `Grant them to {name}? [y/N]`, c.stdout)
			local g = node:grants(name)
			spec.eq(#g.pending == 0, granted, g)
			spec.eq(#g.granted == 2, granted, g)
		end)
	end

	spec.test("off a terminal it says how to grant", { story = { "neocloud", "013" }, ac = 3 }, function(t)
		-- ...off a terminal the app is live and the command prints how to grant.
		local node = t.node()
		local name = node:unique("noterm")
		local d = write_tree(`{node.root}/{name}`, { ["main.luau"] = echo_app(), ["neocloud.json"] = manifest({ apis = HTTP }) })
		local r = node:cli({ "deploy", d })
		spec.ok(
			r.returncode == 0 and spec.contains(r.stdout, "is live as") and spec.contains(r.stdout, "--grant-declared") and spec.contains(r.stdout, "Environment"),
			r
		)
	end)

	spec.test("the pending modules are shown for the operator to grant", { story = { "neocloud", "013" }, ac = 4 }, function(t)
		-- The Environment page shows the pending modules for the operator to grant (the grants view and the project summary
		-- carry them, and granting clears them).
		local node = t.node()
		local app = node:unique("pending")
		node:deploy(app, { ["main.luau"] = echo_app() }, { apis = http_plus("@neoc/json"), grant = false })
		local proj = nil
		for _, p in node:get("/api/projects").data.projects do
			if p.name == app then
				proj = proj or p
			end
		end
		spec.ok(proj ~= nil, "the project is listed")
		spec.ok(same(proj.pending, http_plus("@neoc/json")) and same(node:grants(app).pending, proj.pending), proj)
		node:post(`/api/apps/{app}/grants`, { modules = http_plus("@neoc/json") })
		spec.eq(node:grants(app).pending, {})
	end)

	spec.test("a deploy can name modules to grant that the manifest does not declare", { story = { "neocloud", "013" }, ac = 5 }, function(t)
		-- A deploy can also name modules to grant (`grant`) that the manifest does not declare.
		local node = t.node()
		local app = node:unique("extra")
		local r = node:post(`/api/apps/{app}/deployments`, { files = { ["main.luau"] = echo_app() }, apis = HTTP, grant = http_plus("@neoc/time") })
		spec.ok(r.status == 201 and same(r.data.granted, http_plus("@neoc/time")) and spec.same(r.data.pending, {}), r.data)
		local bad = node:post(`/api/apps/{app}/deployments`, { files = { ["main.luau"] = echo_app() }, grant = { "@neoc/compile" } })
		spec.eq(bad.status, 400, bad)
	end)
end
