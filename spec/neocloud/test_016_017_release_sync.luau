--!nocheck
-- Stories 016 and 017: keeping an app in step with its releases, and auto-deploy against picking the version.

local helpers = require("./helpers")
local proc = require("../harness/proc")

local app_archive, release_of, view = helpers.app_archive, helpers.release_of, helpers.view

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

--- Add an app from releases, accept its held first release, and return its view.
--- opts = { auto = true, first = "v1.0.0", <more source fields> }
local function add(node: any, hosts: any, app: string, pattern: string, opts: any?): any
	local o = table.clone(opts or {})
	local auto = o.auto
	if auto == nil then
		auto = true
	end
	local first = o.first or "v1.0.0"
	o.auto, o.first = nil, nil
	local r = node:put(`/api/apps/{app}/source`, GH(hosts, with({ asset = pattern, auto_deploy = auto }, o)))
	assert(r.status == 200, tostring(r))
	if r.data.live == nil then
		if not auto then
			node:post(`/api/apps/{app}/source/releases/{first}/deploy`)
		end
		local a = node:post(`/api/apps/{app}/source/releases/{first}/accept`)
		assert(a.status == 201, tostring(a))
	end
	return view(node, app)
end

local function sync(node: any, app: string): any
	local r = node:post(`/api/apps/{app}/source/sync`)
	assert(r.status == 200, tostring(r))
	return view(node, app)
end

--- Publish `tag` with one asset `<prefix>-<version>.tar.gz`; opts = { prerelease =, broken =, ... } (the rest goes to app_archive).
local function pub(hosts: any, prefix: string, tag: string, opts: any?)
	local o = table.clone(opts or {})
	local version = string.gsub(tag, "^v+", "")
	local prerelease = o.prerelease
	o.prerelease = nil
	hosts:publish(tag, { [`{prefix}-{version}.tar.gz`] = app_archive(tag, o) }, prerelease == true)
end

--- The `lane` fixture: the asset prefix, with a v1.0.0 published on this test's own fake host.
local function lane(t: any): (any, string)
	local hosts = t.hosts()
	pub(hosts, "app", "v1.0.0")
	return hosts, "app"
end

local function project_of(node: any, app: string): any
	for _, p in node:get("/api/projects").data.projects do
		if p.name == app then
			return p
		end
	end
	return nil
end

return function(spec)
	-- -- 016 -------------------------------------------------------------------------------------------------------------

	spec.test("the webhook is a secret URL that only starts a fetch", { story = { "neocloud", "016" }, ac = 1 }, function(t)
		-- Each app has a webhook URL containing a secret; a request to it starts a fetch and nothing in the request is read or trusted.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("hook")
		local v = add(source_node, hosts, app, lane_ .. "-*.tar.gz")
		local path = v.webhook.path
		local prefix = `/api/webhooks/{app}/`
		local secret = string.sub(path, #prefix + 1)
		spec.ok(spec.startswith(path, prefix) and #secret == 64 and string.find(secret, "[^0-9a-f]") == nil, path)
		pub(hosts, lane_, "v1.1.0")
		-- a delivery with garbage claiming a different release changes nothing but starting a fetch
		local r = source_node:post(path, nil, { data = "not json at all", headers = { ["x-github-event"] = "ping" }, token = false })
		spec.ok(r.status == 202 and spec.same(r.data, { fetching = app }), r)
		spec.ok(
			helpers.until_(function()
				return view(source_node, app).live == "v1.1.0"
			end, 20),
			"the fetch did not find v1.1.0"
		)
		spec.eq(source_node:post(`/api/webhooks/{app}/{string.rep("0", 64)}`, {}, { token = false }).status, 404)
		spec.eq(source_node:post(`/api/webhooks/no-such-app-here/{string.rep("0", 64)}`, {}, { token = false }).status, 404)
	end)

	spec.test("the webhook needs no bearer token even when the API has one", { story = { "neocloud", "016" }, ac = 1 }, function(t)
		-- ...a request to it starts a fetch (the webhook uses its own secret, not the API token).
		local auth_node = t.auth_node()
		local hosts, lane_ = lane(t)
		local app = auth_node:unique("hookauth")
		local r = auth_node:put(`/api/apps/{app}/source`, GH(hosts, { asset = lane_ .. "-*.tar.gz" }))
		spec.eq(r.status, 200, r)
		local path = r.data.webhook.path
		spec.eq(auth_node:post(path, nil, { data = "x", token = false }).status, 202)
		spec.eq(auth_node:get(`/api/apps/{app}/source`, { token = false }).status, 401)
	end)

	spec.test("a burst of deliveries causes at most one fetch at once and one after", { story = { "neocloud", "016" }, ac = 2 }, function(t)
		-- A burst of deliveries causes at most one fetch at once and one after the burst.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("burst")
		local v = add(source_node, hosts, app, lane_ .. "-*.tar.gz")
		local path = v.webhook.path
		proc.sleep(6)
		local before = hosts.listings
		-- six deliveries at once: curl processes started together (the python test used six threads)
		local sent = {}
		for _ = 1, 6 do
			table.insert(
				sent,
				proc.spawn({
					"curl", "-sS", "--noproxy", "*", "-m", "30", "-o", "/dev/null", "-w", "%{http_code}", "-X", "POST",
					"--data-binary", "x", "-H", "Content-Type:", "-H", "Expect:", source_node.url .. path,
				})
			)
		end
		local codes = {}
		for _, bg in sent do
			proc.wait(bg, 40)
			table.insert(codes, proc.stdout(bg))
		end
		proc.sleep(8)
		local fetched = hosts.listings - before
		for _, code in codes do
			spec.eq(code, "202", codes)
		end
		spec.ok(fetched >= 1 and fetched <= 2, `a burst of 6 caused {fetched} fetches`)
	end)

	spec.test("sync now fetches immediately", { story = { "neocloud", "016" }, ac = 3 }, function(t)
		-- Sync now fetches immediately.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("sync")
		add(source_node, hosts, app, lane_ .. "-*.tar.gz", { auto = false })
		pub(hosts, lane_, "v1.2.0")
		local v = sync(source_node, app)
		spec.ok(release_of(v, "v1.2.0") ~= nil and v.latest == "v1.2.0", v)
		spec.eq(source_node:mcp("sync_releases", { app = app }).app, app)
	end)

	spec.test("polling finds a release with no webhook and an unchanged repository costs nothing", { story = { "neocloud", "016" }, ac = 4 }, function(t)
		-- Every node polls each app every 60 seconds (configurable: this node polls every 10) and an app is synced by one node at a
		-- time; an unchanged repository costs no rate limit (answered 304 to the stored ETag).
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("poll")
		add(source_node, hosts, app, lane_ .. "-*.tar.gz")
		pub(hosts, lane_, "v1.3.0")
		spec.ok(
			helpers.until_(function()
				return view(source_node, app).live == "v1.3.0"
			end, 40, 0.5),
			"polling never found v1.3.0"
		)
		local before = hosts.unchanged
		spec.ok(
			helpers.until_(function()
				return hosts.unchanged > before
			end, 30, 0.5),
			"an unchanged repository was not answered 304"
		)
	end)

	spec.test("a release is built once even with several nodes", { story = { "neocloud", "016" }, ac = 5 }, function(t)
		-- A release is built once even with several nodes.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		t.fresh_node("spec-source-b", { database_url = source_node:database(), args = { "--source-poll-secs", "10" } })
		local app = source_node:unique("once")
		add(source_node, hosts, app, lane_ .. "-*.tar.gz", { auto = true })
		local before = hosts.downloads
		pub(hosts, lane_, "v1.4.0")
		spec.ok(helpers.until_(function()
			return view(source_node, app).live == "v1.4.0"
		end, 40, 0.5))
		proc.sleep(12) -- both nodes have polled by now
		spec.eq(hosts.downloads - before, 1, `the archive was downloaded {hosts.downloads - before} times`)
	end)

	-- -- 017 -------------------------------------------------------------------------------------------------------------

	spec.test("with auto-deploy the newest release goes live and newer prereleases become previews", { story = { "neocloud", "017" }, ac = 1 }, function(t)
		-- With auto-deploy on, the newest release goes live once synced and newer prereleases become previews.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("auto")
		add(source_node, hosts, app, lane_ .. "-*.tar.gz")
		pub(hosts, lane_, "v1.1.0")
		pub(hosts, lane_, "v1.2.0-rc.1", { prerelease = true })
		local v = sync(source_node, app)
		spec.eq(v.live, "v1.1.0")
		local rc = release_of(v, "v1.2.0-rc.1")
		spec.ok(rc.status == "preview" and rc.revision ~= nil and rc.revision ~= "", rc)
		spec.eq(source_node:app(`{app}@{rc.revision}`).text, "v1.2.0-rc.1")
		spec.eq(source_node:app(app).text, "v1.1.0")
	end)

	spec.test("with auto-deploy off nothing goes live and the update is shown", { story = { "neocloud", "017" }, ac = 2 }, function(t)
		-- With it off, nothing goes live by itself and the project card and Releases page show that a newer version exists.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("manual")
		local v = add(source_node, hosts, app, lane_ .. "-*.tar.gz", { auto = false })
		spec.ok(v.live == "v1.0.0" or v.live == nil, v)
		pub(hosts, lane_, "v1.5.0")
		v = sync(source_node, app)
		spec.ok(v.live ~= "v1.5.0" and v.latest == "v1.5.0" and v.update_available == true, v)
		spec.eq(project_of(source_node, app).source.latest, "v1.5.0")
	end)

	spec.test("a release built before goes live again without a download", { story = { "neocloud", "017" }, ac = 3 }, function(t)
		-- A release built before goes live again without a download.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("reuse")
		add(source_node, hosts, app, lane_ .. "-*.tar.gz")
		pub(hosts, lane_, "v1.6.0-rc.1", { prerelease = true })
		source_node:post(`/api/apps/{app}/source/sync`)
		spec.eq(release_of(view(source_node, app), "v1.6.0-rc.1").status, "preview")
		local before = hosts.downloads
		local r = source_node:post(`/api/apps/{app}/source/releases/v1.6.0-rc.1/deploy`)
		spec.ok(r.status == 201 and r.data.reused == true and hosts.downloads == before, r.data)
		spec.eq(view(source_node, app).live, "v1.6.0-rc.1")
	end)

	spec.test("a failed release leaves the live one running and shows its reason", { story = { "neocloud", "017" }, ac = 4 }, function(t)
		-- A failed release leaves the live one running and shows its reason.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("fail")
		add(source_node, hosts, app, lane_ .. "-*.tar.gz")
		pub(hosts, lane_, "v1.7.0", { broken = true })
		local v = sync(source_node, app)
		local r = release_of(v, "v1.7.0")
		spec.ok(r.status == "failed" and spec.contains(r.error, "no main.luau"), r)
		spec.ok(v.live == "v1.0.0" and source_node:app(app).text == "v1.0.0", v)
		spec.ok(source_node:wait_log(app, "release v1%.7%.0 could not be deployed", nil, { level = "warn" }), source_node:log_text(app))
	end)

	spec.test("a semver prerelease tag or a GitLab upcoming release counts as a prerelease", { story = { "neocloud", "017" }, ac = 5 }, function(t)
		-- A GitLab upcoming release or a semver prerelease tag counts as a prerelease.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("gl")
		local r = source_node:put(`/api/apps/{app}/source`, GL(hosts, { asset = lane_ .. "-*.tar.gz" }))
		spec.eq(r.status, 200, r)
		pub(hosts, lane_, "v2.0.0-rc.1") -- not marked a prerelease by the host: GitLab only has `upcoming_release`
		hosts:publish("v2.1.0", { [`{lane_}-2.1.0.tar.gz`] = app_archive("v2.1.0") }, false, true)
		local v = sync(source_node, app)
		spec.eq(release_of(v, "v2.0.0-rc.1").prerelease, true, release_of(v, "v2.0.0-rc.1"))
		spec.eq(release_of(v, "v2.1.0").prerelease, true, release_of(v, "v2.1.0"))
		spec.eq(release_of(v, "v1.0.0").prerelease, false)
	end)

	spec.test("with auto-deploy off every release offers deploy and preview", { story = { "neocloud", "017" }, ac = 6 }, function(t)
		-- With auto-deploy off, every release offers Deploy and Preview so a person picks the version.
		local source_node = t.source_node()
		local hosts, lane_ = lane(t)
		local app = source_node:unique("pick")
		add(source_node, hosts, app, lane_ .. "-*.tar.gz", { auto = false })
		pub(hosts, lane_, "v1.8.0")
		source_node:post(`/api/apps/{app}/source/sync`)
		local p = source_node:post(`/api/apps/{app}/source/releases/v1.8.0/preview`)
		spec.eq(p.status, 201, p)
		local rev = release_of(view(source_node, app), "v1.8.0").revision
		spec.ok(source_node:app(`{app}@{rev}`).text == "v1.8.0" and source_node:app(app).text == "v1.0.0")
		local d = source_node:post(`/api/apps/{app}/source/releases/v1.8.0/deploy`)
		spec.ok(d.status == 201 or d.status == 202, d)
	end)
end
