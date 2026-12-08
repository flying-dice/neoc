--!nocheck
-- Stories 018 and 019: holding a release that asks for more modules, and changing an app's source.

local helpers = require("./helpers")
local proc = require("../harness/proc")

local HTTP_ONLY, app_archive, echo_text, release_of, same, view = helpers.HTTP_ONLY, helpers.app_archive, helpers.echo_text, helpers.release_of, helpers.same, helpers.view

--- `dict({...}, **kw)`: the base fields with the given ones laid over them.
local function with(base: any, kw: any?): any
	for k, v in kw or {} do
		base[k] = v
	end
	return base
end

local function GH(hosts: any, kw: any?): any
	return with({ kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps" }, kw)
end

local function GL(hosts: any, kw: any?): any
	return with({ kind = "gitlab", url = hosts.gl_origin, token = hosts.GL_TOKEN, location = "team/apps" }, kw)
end

--- `HTTP_ONLY + extra`.
local function http_plus(...: string): { string }
	local out = table.clone(HTTP_ONLY)
	for _, m in { ... } do
		table.insert(out, m)
	end
	return out
end

--- Publish `tag` with the asset `app-<version>.tar.gz`, declaring `apis` (default: neocloud:http only).
local function pub(hosts: any, tag: string, apis: { string }?, opts: any?)
	local o = table.clone(opts or {})
	o.apis = apis
	hosts:publish(tag, { [`app-{string.gsub(tag, "^v+", "")}.tar.gz`] = app_archive(tag, o) })
end

local function sync(node: any, app: string): any
	assert(node:post(`/api/apps/{app}/source/sync`).status == 200)
	return view(node, app)
end

--- The `live` fixture: an auto-deploy app on this test's own host with v1.0.0 live and granted exactly neocloud:http.
local function live(t: any): (any, any, string)
	local source_node, hosts = t.source_node(), t.hosts()
	pub(hosts, "v1.0.0")
	local app = source_node:unique("held")
	local r = source_node:put(`/api/apps/{app}/source`, GH(hosts, { asset = "app-*.tar.gz" }))
	assert(r.status == 200 and release_of(r.data, "v1.0.0").needs_approval, tostring(r))
	assert(source_node:post(`/api/apps/{app}/source/releases/v1.0.0/accept`).status == 201)
	return source_node, hosts, app
end

local function project_of(node: any, app: string): any
	for _, p in node:get("/api/projects").data.projects do
		if p.name == app then
			return p
		end
	end
	return nil
end

local function anyHistory(n: any, app: string, by: string, module: string): boolean
	for _, e in n:history(app) do
		if e.by == by and e.module == module then
			return true
		end
	end
	return false
end

return function(spec)
	spec.test("a release declaring the granted modules or fewer deploys as usual", { story = { "neocloud", "018" }, ac = 1 }, function(t)
		-- A release declaring the granted modules or fewer deploys as usual.
		local n, h, app = live(t)
		n:post(`/api/apps/{app}/grants/%40neoc%2Fjson`)
		pub(h, "v1.1.0", http_plus("@neoc/json"))
		spec.eq(sync(n, app).live, "v1.1.0")
		pub(h, "v1.2.0", HTTP_ONLY)
		spec.eq(sync(n, app).live, "v1.2.0")
		spec.ok(same(n:grants(app).granted, http_plus("@neoc/json")), "grants stay as they were when a release declares fewer")
	end)

	spec.test("a release declaring more is held with the extra modules even with auto-deploy", { story = { "neocloud", "018" }, ac = 2 }, function(t)
		-- A release declaring more is shown as needing approval, with the extra modules listed, and is not deployed, even with
		-- auto-deploy on.
		local n, h, app = live(t)
		pub(h, "v1.1.0", http_plus("@neoc/regex"))
		local v = sync(n, app)
		local r = release_of(v, "v1.1.0")
		spec.ok(r.status == "needs-approval" and r.needs_approval == true and spec.same(r.extra, { "@neoc/regex" }), r)
		spec.eq(v.live, "v1.0.0")
		local proj = project_of(n, app)
		spec.ok(proj.source.needs_approval == "v1.1.0" and spec.same(proj.source.extra, { "@neoc/regex" }), proj)
		local by_hand = n:post(`/api/apps/{app}/source/releases/v1.1.0/deploy`)
		spec.ok(by_hand.status == 202 and by_hand.data.needs_approval == true and spec.same(by_hand.data.extra, { "@neoc/regex" }), by_hand)
		local via_mcp = n:mcp("deploy_release", { app = app, tag = "v1.1.0" })
		spec.ok(via_mcp.needs_approval == true and via_mcp.live == false, via_mcp)
	end)

	spec.test("the live version keeps running while a release is held", { story = { "neocloud", "018" }, ac = 3 }, function(t)
		-- The live version keeps running while a release is held.
		local n, h, app = live(t)
		pub(h, "v1.1.0", http_plus("@neoc/regex"))
		sync(n, app)
		spec.ok(n:app(app).text == "v1.0.0" and n:app(app).headers["x-neocloud-revision"] == n:get("/api/apps").data.apps[app])
	end)

	spec.test("accepting makes the grants exactly what the release declares", { story = { "neocloud", "018" }, ac = 4 }, function(t)
		-- Accepting makes the app's grants exactly the modules that release declares and deploys it; nothing in a release grants
		-- itself.
		local n, h, app = live(t)
		n:post(`/api/apps/{app}/grants/%40neoc%2Ftime`)
		pub(h, "v1.1.0", http_plus("@neoc/regex"))
		sync(n, app)
		spec.hasnt(n:grants(app).granted, "@neoc/regex", "nothing grants itself")
		spec.eq(n:post(`/api/apps/{app}/source/releases/v1.1.0/accept`).status, 201)
		spec.eq(view(n, app).live, "v1.1.0")
		spec.ok(same(n:grants(app).granted, http_plus("@neoc/regex")), "@neoc/time, no longer declared, is revoked")
	end)

	spec.test("approval can be given from the API or MCP", { story = { "neocloud", "018" }, ac = 5 }, function(t)
		-- Approval can be given from the Releases page (the API behind it), the API or MCP.
		local n, h, app = live(t)
		pub(h, "v1.1.0", http_plus("@neoc/regex"))
		sync(n, app)
		local out = n:mcp("accept_release", { app = app, tag = "v1.1.0" })
		spec.ok(out.live == true and out.revision ~= nil and out.revision ~= "", out)
		spec.eq(view(n, app).live, "v1.1.0")
		spec.ok(anyHistory(n, app, "mcp", "@neoc/regex"), n:history(app))
		pub(h, "v1.2.0", http_plus("@neoc/regex", "@neoc/csv"))
		sync(n, app)
		spec.eq(n:post(`/api/apps/{app}/source/releases/v1.2.0/accept`).status, 201)
		spec.ok(anyHistory(n, app, "install", "@neoc/csv"), n:history(app))
	end)

	spec.test("only the newest held release waits and an older one can still be deployed by hand", { story = { "neocloud", "018" }, ac = 6 }, function(t)
		-- Only the newest held release waits: an older held release is superseded, though a person can still deploy it by hand.
		local n, h, app = live(t)
		pub(h, "v2.0.0", http_plus("@neoc/hex"))
		sync(n, app)
		pub(h, "v2.1.0", http_plus("@neoc/hex", "@neoc/diff"))
		local v = sync(n, app)
		spec.eq(release_of(v, "v2.1.0").status, "needs-approval")
		local older = release_of(v, "v2.0.0")
		spec.ok(older.status == "superseded" and older.needs_approval == false, older)
		local again = n:post(`/api/apps/{app}/source/releases/v2.0.0/deploy`)
		spec.ok(again.status == 202 and again.data.needs_approval == true, again)
		v = view(n, app)
		spec.ok(release_of(v, "v2.0.0").status == "superseded" and release_of(v, "v2.1.0").status == "needs-approval", v)
		spec.eq(n:post(`/api/apps/{app}/source/releases/v2.0.0/accept`).status, 201)
		spec.eq(view(n, app).live, "v2.0.0")
	end)

	spec.test("after a revoke the live release is held again from the catalog but not directly", { story = { "neocloud", "018" }, ac = 7 }, function(t)
		-- After a revoke, deploying the live release again from the catalog holds it again; a direct deploy is not held and
		-- leaves the module pending.
		local n, h, app = live(t)
		n:delete(`/api/apps/{app}/grants/neocloud:http`)
		local again = n:post(`/api/apps/{app}/source/releases/v1.0.0/deploy`)
		spec.ok(again.status == 202 and again.data.needs_approval == true and spec.same(again.data.extra, HTTP_ONLY), again)
		local direct = n:deploy(app, { ["main.luau"] = echo_text("direct") }, { apis = HTTP_ONLY, grant = false })
		spec.ok(direct.status == 201 and spec.same(direct.data.pending, HTTP_ONLY) and spec.same(direct.data.granted, {}), direct)
	end)

	-- -- story 019 ------------------------------------------------------------------------------------------------------

	spec.test("saving without a token keeps the stored one and a new host requires it again", { story = { "neocloud", "019" }, ac = 1 }, function(t)
		-- Saving without a token keeps the stored one; changing the host requires the token again.
		local n, h, app = live(t)
		local kept = n:put(`/api/apps/{app}/source`, { location = "acme/apps", asset = "app-*.tar.gz", auto_deploy = false })
		spec.ok(kept.status == 200 and kept.data.token == true and kept.data.auto_deploy == false and kept.data.sync_error == nil, kept.data)
		local moved = n:put(`/api/apps/{app}/source`, { kind = "gitlab", url = h.gl_origin, location = "team/apps", asset = "app-*.tar.gz" })
		spec.ok(moved.status == 400 and spec.contains(string.lower(moved.error), "token"), moved)
		spec.eq(view(n, app).kind, "github")
		local again = n:put(`/api/apps/{app}/source`, GL(h, { asset = "app-*.tar.gz" }))
		spec.ok(again.status == 200 and again.data.kind == "gitlab", again)
	end)

	spec.test("a token never follows an app to another host", { story = { "neocloud", "019" }, ac = 2 }, function(t)
		-- A token never follows an app to another host.
		local n, h, app = live(t)
		local moved = n:put(`/api/apps/{app}/source`, { kind = "github", url = h.gl_origin, location = "acme/apps", asset = "app-*.tar.gz" })
		spec.eq(moved.status, 400, moved)
		spec.hasnt(table.concat(h.requests_seen, "\n"), h.GH_TOKEN)
	end)

	spec.test("a change is checked as on add and the live revision is untouched", { story = { "neocloud", "019" }, ac = 3 }, function(t)
		-- The change is checked as on add and the live revision is untouched.
		local n, h, app = live(t)
		local before = n:get("/api/apps").data.apps[app]
		local bad = n:put(`/api/apps/{app}/source`, { location = "acme/secret", asset = "app-*.tar.gz" })
		spec.eq(bad.status, 400, bad)
		spec.ok(spec.endswith(view(n, app).location, "acme/apps"), "a refused change stores nothing")
		local ok = n:put(`/api/apps/{app}/source`, { location = "acme/apps", asset = "app-*.tar.gz", auto_deploy = false })
		spec.eq(ok.status, 200, ok)
		spec.ok(n:get("/api/apps").data.apps[app] == before and n:app(app).text == "v1.0.0")
	end)

	spec.test("remove token deletes it and removing the app from the catalog keeps it running", { story = { "neocloud", "019" }, ac = 4 }, function(t)
		-- Remove token deletes the stored token; removing the app from the catalog stops following releases and keeps the app
		-- running.
		local n, h, app = live(t)
		h.public = true -- a public repository needs no token, so the stored one can go
		local removed = n:put(`/api/apps/{app}/source`, { location = "acme/apps", asset = "app-*.tar.gz", token = "" })
		spec.eq(removed.data.token, false, removed.data)
		local hook = view(n, app).webhook.path
		spec.eq(n:delete(`/api/apps/{app}/source`).status, 204)
		spec.eq(n:get(`/api/apps/{app}/source`).status, 404)
		spec.eq(n:app(app).text, "v1.0.0", "the app keeps running")
		spec.eq(n:post(hook, nil, { data = "x", token = false }).status, 404, "its webhook is gone")
		local before = h.listings
		pub(h, "v1.5.0")
		proc.sleep(12)
		spec.eq(h.listings, before, "an app removed from the catalog is no longer polled")
	end)
end
