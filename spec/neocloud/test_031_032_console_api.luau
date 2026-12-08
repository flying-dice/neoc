--!nocheck
-- Stories 031 and 032: the API behind the console's Projects screen and app pages.
--
-- The screens themselves (search box, cards, dialogs, editors) are covered by spec/neocloud/ui; here
-- each screen's data is checked: what it reads and what its buttons call.

local helpers = require("./helpers")

local HTTP, app_archive, echo_app, routed, same, view = helpers.HTTP, helpers.app_archive, helpers.echo_app, helpers.routed, helpers.same, helpers.view

local function concat(a, b)
	local out = table.clone(a)
	for _, v in b do
		table.insert(out, v)
	end
	return out
end

--- The project card of `name`.
local function card(node, name)
	for _, p in node:get("/api/projects").data.projects do
		if p.name == name then
			return p
		end
	end
	return nil
end

return function(spec)
	spec.test("projects shows the nodes and a card per app with revision content and newer or held release", { story = { "neocloud", "031" }, ac = 1 }, function(t)
		-- Projects shows the cluster's nodes and a card per app with its live revision, what it holds and any newer or held
		-- release.
		local n, hosts = t.source_node(), t.hosts()
		local direct = n:unique("card")
		n:deploy(direct, { ["main.luau"] = echo_app(), ["public/a.txt"] = "a" }, {
			apis = concat(HTTP, { "@neoc/json" }),
			vars = { A = "1" },
			crons = { "*/5 * * * *" },
		})
		hosts:publish("v1.0.0", { ["c-1.0.0.tar.gz"] = app_archive("v1.0.0") })
		local cat = n:unique("held")
		n:put(`/api/apps/{cat}/source`, { kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps", asset = "c-*" })
		n:post(`/api/apps/{cat}/source/releases/v1.0.0/accept`)
		hosts:publish("v2.0.0", { ["c-2.0.0.tar.gz"] = app_archive("v2.0.0", { apis = concat(HTTP, { "@neoc/csv" }) }) })
		n:post(`/api/apps/{cat}/source/sync`)
		local names = {}
		for _, x in n:get("/api/cluster").data.nodes do
			table.insert(names, x.name)
		end
		spec.has(names, "spec-source")
		local cards = {}
		for _, p in n:get("/api/projects").data.projects do
			cards[p.name] = p
		end
		local d = cards[direct]
		spec.ok(
			d.revision == n:get("/api/apps").data.apps[direct] and d.assets == 1 and d.vars == 1 and spec.same(d.crons, { "*/5 * * * *" }),
			spec.show(d)
		)
		spec.ok(spec.same(d.pending, {}) and d.source == nil, spec.show(d))
		local c = cards[cat]
		spec.ok(c.source.kind == "github" and c.source.latest == "v2.0.0" and c.source.needs_approval == "v2.0.0", spec.show(c))
		spec.ok(spec.same(c.source.extra, { "@neoc/csv" }) and c.revision ~= nil and c.revision ~= "", spec.show(c))
	end)

	spec.test("add from releases and new from template are available", { story = { "neocloud", "031" }, ac = 2 }, function(t)
		-- Add from releases and New from template are on the screen (the calls behind them: `GET /api/sources`, `PUT
		-- .../source`, `GET /api/templates`, `POST .../init`).
		local node = t.node()
		local kinds = {}
		for _, k in node:get("/api/sources").data.kinds do
			table.insert(kinds, k.kind)
		end
		spec.eq(kinds, { "github", "gitlab" })
		spec.has(node:get("/api/templates").data.templates, "hello")
		local app = node:unique("fromtpl")
		local r = node:post(`/api/apps/{app}/init`, { template = "hello" })
		spec.ok(r.status == 201 and r.data.revision ~= nil, r)
		local g = node:grants(app)
		spec.ok(spec.same(g.pending, {}) and #g.granted > 0, "a template's modules are granted when it is created")
		spec.eq(node:app(app).status, 200)
		local again = node:post(`/api/apps/{app}/init`, { template = "hello" })
		spec.ok(again.status == 409 and spec.contains(again.error, `there is already an app called {app}`), again)
		local st = node:post(`/api/apps/{node:unique("x")}/init`, { template = "no-such" }).status
		spec.ok(st == 400 or st == 404, st)
	end)

	spec.test("opening a card shows that apps pages", { story = { "neocloud", "031" }, ac = 3 }, function(t)
		-- Opening a card shows that app's pages (every per-app page has its data route).
		local node = t.node()
		local app = node:unique("pages")
		node:deploy(app, { ["main.luau"] = echo_app() }, { apis = HTTP })
		for _, path in { "deployments", "grants", "grants-history", "secrets", "kv", "queues", "logs" } do
			spec.eq(node:get(`/api/apps/{app}/{path}`).status, 200, path)
		end
		spec.eq(node:post(`/api/apps/{app}/sql`, { sql = "select 1 as one" }).status, 200)
		spec.eq(node:app(app).status, 200)
	end)

	spec.test("the request runner calls the app and shows the response", { story = { "neocloud", "032" }, ac = 1 }, function(t)
		-- Overview has a request runner that calls the app and shows the response (`POST /api/apps/<app>/invoke`; the
		-- body shown is cut at 64 KiB).
		local node = t.node()
		local app = node:unique("runner")
		local code = routed(
			'if req.path == "/big" then return string.rep("x", 100000) end\n'
				.. 'if req.path == "/echo" then return req.method .. ":" .. req:text() .. ":" .. req.path end',
			"local _ = 0"
		)
		node:deploy(app, { ["main.luau"] = code }, { apis = HTTP })
		local r = node:post(`/api/apps/{app}/invoke`, { method = "POST", path = "/echo", body = "payload", headers = { ["x-probe"] = "yes" } })
		spec.ok(r.status == 200 and r.data.status == 200 and r.data.body == "POST:payload:/echo" and r.data.node == "spec-a", r)
		spec.eq(r.data.headers["x-neocloud-revision"], node:get("/api/apps").data.apps[app])
		local big = node:post(`/api/apps/{app}/invoke`, { path = "/big" }).data
		spec.ok(big.truncated == true and #big.body == 64 * 1024)
		spec.eq(node:post(`/api/apps/{app}/invoke`, { path = "/nope" }).data.status, 404)
	end)

	spec.test("the code editor deploys and shows the resulting revision", { story = { "neocloud", "032" }, ac = 2 }, function(t)
		-- The code editor deploys and shows the resulting revision (a deploy that leaves modules pending says so).
		local node = t.node()
		local app = node:unique("editor")
		local r = node:deploy(app, { ["main.luau"] = echo_app("v1") }, { apis = concat(HTTP, { "@neoc/json" }), grant = false })
		spec.ok(
			r.status == 201 and r.data.revision ~= nil and r.data.label ~= nil and r.data.label ~= "" and same(r.data.pending, concat(HTTP, { "@neoc/json" })),
			r
		)
		local got = node:get(`/api/apps/{app}/deployments/{r.data.revision}`).data
		spec.eq(got.bundle.files, { ["main.luau"] = echo_app("v1") })
	end)

	spec.test("deployments lists revisions with preview and make live", { story = { "neocloud", "032" }, ac = 3 }, function(t)
		-- Deployments lists revisions with Preview and Rollback (labelled Make live).
		local node = t.node()
		local app = node:unique("revs")
		local a = node:deploy(app, { ["main.luau"] = echo_app("a") }, { apis = HTTP, label = "first" }).data.revision
		local b = node:deploy(app, { ["main.luau"] = echo_app("b") }, { apis = HTTP, label = "second" }).data.revision
		local revs = node:get(`/api/apps/{app}/deployments`).data.revisions
		spec.ok(revs[1].id == b and revs[2].id == a and #revs == 2 and revs[1].label == "second" and revs[2].label == "first", "newest first")
		spec.ok(revs[1].active == true and revs[2].active == false, spec.show(revs))
		spec.eq(node:app(`{app}@{a}`).text, "a")
		spec.eq(node:post(`/api/apps/{app}/rollback`, { revision = a }).status, 200)
		spec.eq(node:get(`/api/apps/{app}/deployments`).data.revisions[2].active, true)
	end)

	spec.test("environment key value sql queues and logs pages have their data", { story = { "neocloud", "032" }, ac = 4 }, function(t)
		-- Environment holds variables, secrets and modules; Key-value browses namespaces; SQL runs a statement; Queues shows
		-- dead letters and Redrive; Logs is live (and Key-value is read-only).
		local node = t.node()
		local app = node:unique("env")
		local code = routed('require("neocloud:kv").put("n:1", 1) return "ok"', "local _ = 0")
		node:deploy(app, { ["main.luau"] = code }, { apis = concat(HTTP, { "neocloud:kv" }), vars = { GREETING = "hi" } })
		node:app(app)
		local p = card(node, app)
		spec.ok(p.vars == 1 and p.granted ~= nil and #p.granted > 0, spec.show(p))
		node:put(`/api/apps/{app}/secrets/S`, { value = "v" })
		spec.eq(node:get(`/api/apps/{app}/secrets`).data, { secrets = { "S" } })
		local kv = node:get(`/api/apps/{app}/kv`, { params = { prefix = "n:" } }).data.entries
		spec.eq(kv[1].key, "n:1")
		local st = node:put(`/api/apps/{app}/kv`, { key = "a", value = 1 }).status
		spec.ok(st == 404 or st == 405, "key-value is read-only")
		spec.eq(node:post(`/api/apps/{app}/sql`, { sql = "create table t (v int)" }).status, 200)
		spec.eq(node:get(`/api/apps/{app}/queues`).data.dead_letters, {})
		spec.eq(node:post(`/api/apps/{app}/dead-letters/redrive`).data, { redriven = 0 })
		spec.ok(node:wait_log(app, "deployed") ~= nil)
	end)

	spec.test("releases shows the source for a catalog app and says directly deployed otherwise", { story = { "neocloud", "032" }, ac = 5 }, function(t)
		-- Releases (for an app installed from releases) shows its source, webhook and releases; for any other app it says the
		-- app is deployed directly.
		local n, hosts = t.source_node(), t.hosts()
		local direct = n:unique("direct")
		n:deploy(direct)
		spec.eq(n:get(`/api/apps/{direct}/source`).status, 404)
		hosts:publish("v1.0.0", { ["r-1.0.0.tar.gz"] = app_archive("v1.0.0") })
		local cat = n:unique("fromrel")
		n:put(`/api/apps/{cat}/source`, { kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps", asset = "r-*" })
		local v = view(n, cat)
		spec.ok(v.kind == "github" and spec.startswith(v.webhook.path, `/api/webhooks/{cat}/`) and v.releases[1].tag == "v1.0.0", spec.show(v))
		spec.eq(card(n, direct).source, nil)
	end)
end
