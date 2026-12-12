--!nocheck
-- Story 045: Run the same apps in separate namespaces (decision 043). The console's criterion (8) is covered by the
-- console's stories and its Projects page test (spec/neocloud/ui).

local helpers = require("./helpers")
local proc = require("../harness/proc")
local target = require("../harness/target")

local STORY = { "neocloud", "045" }
local routed, obj, psql = helpers.routed, helpers.obj, helpers.psql
local HTTP = helpers.HTTP

--- A namespace no other test uses: `n` and the random part of a unique name (lowercase hex digits and a counter).
local function namespace(): string
	return "n" .. (string.gsub(string.sub(helpers.Node.unique(nil, "n"), 3), "%-", ""))
end

local function qualified(ns: string, app: string): string
	return `{ns}~{app}`
end

-- An app with its own KV, SQL and secret, seeded with COPY_NAME so two copies can be told apart.
local DATA_APP = routed(
	[[
  if req.path == "/" then return "COPY_NAME" end
  if req.path == "/seed" then
    kv.put("k", "COPY_NAME")
    cache.set("c", "COPY_NAME")
    sql.exec("CREATE TABLE IF NOT EXISTS t (v text)")
    sql.exec("INSERT INTO t VALUES ($1)", { "COPY_NAME" })
    return "seeded"
  end
  if req.path == "/kv" then return kv.get("k") or "none" end
  if req.path == "/got" then return kv.get("got") or "none" end
  if req.path == "/cache" then return cache.get("c") or "none" end
  if req.path == "/ran" then return kv.get("ran") or "none" end
  if req.path == "/secret" then return env.get("S") or "none" end]],
	[[
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local env = require("neocloud:env")
local cache = require("neocloud:cache")
require("neocloud:queue").on_message("jobs", function() kv.put("got", "COPY_NAME") end)
require("neocloud:cron").on_schedule(function() kv.put("ran", "COPY_NAME") end)]]
)
local DATA_APIS =
	{ "neocloud:http", "neocloud:kv", "neocloud:sql", "neocloud:env", "neocloud:queue", "neocloud:cron", "neocloud:cache" }

local function deployData(spec, node, app: string, value: string)
	local r = node:deploy(app, { ["main.luau"] = spec.replace(DATA_APP, "COPY_NAME", value) }, {
		apis = DATA_APIS,
		queues = { jobs = { max_retries = 0 } },
		crons = { "* * * * *" },
	})
	spec.eq(r.status, 201, r)
	spec.eq(node:app(app, "/seed").text, "seeded", app)
end

local function project(node, app: string): any
	for _, p in node:get("/api/projects").data.projects do
		if p.app == app then
			return p
		end
	end
	return nil
end

-- A provider sharing two KV namespaces: `registry` with every app of its namespace, `catalog` with CONSUMER only.
local OWNER = routed(
	[[
  if req.path == "/seed" then
    registry:put("who", "VALUE")
    catalog:put("who", "VALUE")
    return "seeded"
  end]],
	[[
local registry = require("kv://OWNER/registry")
local catalog = require("kv://OWNER/catalog")]]
)

local CONSUMER = routed([[
  local ok, result = pcall(function()
    if req.path == "/registry" then return require("kv://OWNER/registry"):get("who") end
    if req.path == "/catalog" then return require("kv://OWNER/catalog"):get("who") end
    if req.path == "/named" then return require("kv://OWNER/registry").uri end
  end)
  return if ok then result else http.response(403, { error = tostring(result) })]])

local function deployOwner(spec, node, app: string, owner: string, consumer: string, value: string)
	local r = node:deploy(app, { ["main.luau"] = spec.replace(spec.replace(OWNER, "OWNER", owner), "VALUE", value) }, {
		apis = { "neocloud:http", "neocloud:kv" },
		resources = { kv = { registry = { share = "*" }, catalog = { share = { consumer } } } },
		resource_allowlist = { `kv://{owner}/*` },
	})
	spec.eq(r.status, 201, r)
	spec.eq(node:app(app, "/seed").text, "seeded", app)
end

-- exact URIs, not a pattern: an exact reference holds the owner's deletion back
local function deployConsumer(spec, node, app: string, owner: string)
	local r = node:deploy(app, { ["main.luau"] = spec.replace(CONSUMER, "OWNER", owner) }, {
		resource_allowlist = { `kv://{owner}/registry`, `kv://{owner}/catalog` },
	})
	spec.eq(r.status, 201, r)
end

return function(spec)
	spec.test("a namespace is lowercase letters and digits and default apps keep their names", { story = STORY, ac = 1 }, function(t)
		-- A namespace is named by 1-16 lowercase letters and digits, starting with a letter. Apps that are not in a namespace
		-- are in the default namespace, and they keep their names, routes and data exactly as before.
		local node = t.node()
		local app = node:unique("ns-name")
		for _, bad in { "Dev", "1dev", "abcdefghijklmnopq", "de-v", "" } do
			local r = node:deploy(`{bad}~{app}`)
			spec.ok(r.status == 400 and spec.contains(r.error, "namespace"), `{bad}: {spec.show(r)}`)
		end
		spec.eq(node:deploy(`abcdefghijklmnop~{app}`).status, 201, "16 characters")
		spec.eq(node:deploy(`a~{app}`).status, 201, "one letter")

		local plain = node:unique("plain")
		deployData(spec, node, plain, "prod")
		spec.eq(node:app(plain).text, "prod")
		spec.eq(node:app(plain, "/kv").text, "prod")
		local listed = project(node, plain)
		spec.ok(listed ~= nil and listed.namespace == "" and listed.name == plain, listed)
		local stored = psql(node, `select count(*) from kv where app = '{plain}'`)
		if stored ~= nil then
			spec.eq(stored, "1", "the default namespace keeps the bare name as its key")
			local role = "nc_app_" .. string.gsub(plain, "%-", "_")
			spec.eq(psql(node, `select count(*) from pg_roles where rolname = '{role}'`), "1")
		end
	end)

	spec.test("the control api mcp and command line take a qualified name", { story = STORY, ac = 2 }, function(t)
		-- The control API, MCP and the command line accept a qualified name wherever they take an app; the command line also
		-- takes --namespace (NEOCLOUD_NAMESPACE). /api/projects lists the apps of every namespace with `namespace` and `name`.
		local node = t.node()
		local ns, app = namespace(), node:unique("edges")
		local q = qualified(ns, app)
		spec.eq(node:deploy(q, nil, { apis = HTTP }).status, 201)
		spec.eq(node:get(`/api/apps/{q}/grants`).data.granted, { "neocloud:http" })
		spec.eq(#node:get(`/api/apps/{q}/deployments`).data.revisions, 1)
		spec.eq(#node:mcp("list_revisions", { app = q }), 1)
		local listed = project(node, q)
		spec.ok(listed ~= nil and listed.namespace == ns and listed.name == app, listed)

		local set = node:cli({ "secret", "set", app, "S", "from-flag", "--namespace", ns })
		spec.ok(set.returncode == 0 and spec.contains(set.stdout, q), spec.show(set))
		spec.eq(node:get(`/api/apps/{q}/secrets`).data.secrets, { "S" })
		local viaEnv = node:cli({ "secret", "set", app, "T", "from-env" }, { env = { NEOCLOUD_NAMESPACE = ns } })
		spec.eq(viaEnv.returncode, 0, viaEnv)
		spec.eq(node:get(`/api/apps/{q}/secrets`).data.secrets, { "S", "T" })
		spec.eq(node:get(`/api/apps/{app}/secrets`).data.secrets, {}, "the bare name is another app")
		local badEnv = node:cli({ "secret", "list", app }, { env = { NEOCLOUD_NAMESPACE = "Dev" } })
		spec.ok(badEnv.returncode ~= 0 and spec.contains(badEnv.stderr, "NEOCLOUD_NAMESPACE"), badEnv)
		-- a blank NEOCLOUD_URL (no --url) is refused, never read as this machine's default node
		local blankUrl = proc.run({ node.binary, "secret", "list", app }, { env = helpers.clean_env({ NEOCLOUD_URL = " " }) })
		spec.ok(blankUrl.code ~= 0 and spec.contains(blankUrl.stderr, "NEOCLOUD_URL is blank"), blankUrl)
		local emptyEnv = node:cli({ "secret", "list", app }, { env = { NEOCLOUD_NAMESPACE = "" } })
		spec.ok(emptyEnv.returncode ~= 0 and spec.contains(emptyEnv.stderr, "NEOCLOUD_NAMESPACE is empty"), emptyEnv)
		local qualifiedArg = node:cli({ "secret", "list", q })
		spec.ok(qualifiedArg.returncode == 0 and spec.contains(qualifiedArg.stdout, "T"), qualifiedArg)
		local clash = node:cli({ "secret", "list", `other~{app}`, "--namespace", ns })
		spec.ok(clash.returncode ~= 0 and spec.contains(clash.stderr, "namespace"), clash)

		-- `deploy --app` deploys a folder to the app it names, qualified, whatever its manifest says
		local folder = helpers.write_tree(t:tmp() .. "/folder", {
			["main.luau"] = helpers.echo_app("from a folder"),
			["neocloud.json"] = '{"app": "manifest-name", "apis": ["neocloud:http"]}',
		})
		local cliDeploy = node:cli({ "deploy", folder, "--app", `{ns}~{app}-folder`, "--grant-declared" })
		spec.ok(cliDeploy.returncode == 0 and spec.contains(cliDeploy.stdout, `{ns}~{app}-folder`), cliDeploy)
		spec.eq(node:app(`{ns}~{app}-folder`).text, "from a folder")
		local asFlag = node:cli({ "deploy", folder, "--app", `{app}-flag`, "--namespace", ns, "--grant-declared" })
		spec.ok(asFlag.returncode == 0, asFlag)
		spec.eq(node:app(`{ns}~{app}-flag`).text, "from a folder")

		local apps = node:cli({ "apps", "--namespace", ns })
		spec.ok(apps.returncode == 0 and spec.contains(apps.stdout, q), apps)
		local rm = node:cli({ "apps", "rm", app, "--namespace", ns })
		spec.ok(rm.returncode == 0 and spec.contains(rm.stdout, `deleted {q}`), rm)
		spec.eq(node:get(`/api/apps/{q}/grants`).status, 404)

		-- the namespace may also come before `rm`; the default namespace's app of that name stays
		local twin = node:unique("rm-twin")
		spec.eq(node:deploy(twin, nil, { apis = HTTP }).status, 201)
		spec.eq(node:deploy(qualified(ns, twin), nil, { apis = HTTP }).status, 201)
		local before = node:cli({ "apps", "--namespace", ns, "rm", twin })
		spec.ok(before.returncode == 0 and spec.contains(before.stdout, `deleted {ns}~{twin}`), before)
		spec.eq(node:get(`/api/apps/{qualified(ns, twin)}/grants`).status, 404)
		spec.eq(node:get(`/api/apps/{twin}/grants`).status, 200, "the default namespace's app is untouched")
	end)

	spec.test("the same app in two namespaces shares nothing", { story = STORY, ac = 3 }, function(t)
		-- Deploying dev~notes shares nothing with notes: revisions, grants, secrets, KV, SQL... A deploy, rollback, grant
		-- change or deletion in one namespace leaves every other namespace's apps as they were.
		local node = t.node()
		local ns, app = namespace(), node:unique("twin")
		local q = qualified(ns, app)
		deployData(spec, node, app, "prod")
		deployData(spec, node, q, "dev")
		spec.eq(node:app(app).text, "prod")
		spec.eq(node:app(q).text, "dev")
		spec.eq(node:app(app, "/kv").text, "prod")
		spec.eq(node:app(q, "/kv").text, "dev")
		spec.eq(node:app(app, "/cache").text, "prod", "the same cache key holds each copy's own value")
		spec.eq(node:app(q, "/cache").text, "dev")
		local rows = function(a)
			return node:post(`/api/apps/{a}/sql`, { sql = "select v from t" }).data.rows
		end
		spec.eq(rows(app), { { v = "prod" } })
		spec.eq(rows(q), { { v = "dev" } })

		-- the same queue name and cron schedule in both copies: each consumes its own messages and runs its own schedule
		node:post(`/api/apps/{q}/queues/jobs/messages`, { body = { to = "dev" } })
		spec.ok(helpers.until_(function()
			return node:app(q, "/got").text == "dev" or nil
		end, 20), "the dev copy consumed its message")
		spec.eq(node:app(app, "/got").text, "none", "the default copy got none of dev's messages")
		node:post(`/api/apps/{app}/queues/jobs/messages`, { body = { to = "prod" } })
		spec.ok(helpers.until_(function()
			return node:app(app, "/got").text == "prod" or nil
		end, 20), "the default copy consumed its message")
		spec.ok(helpers.until_(function()
			return (node:app(app, "/ran").text == "prod" and node:app(q, "/ran").text == "dev") or nil
		end, 75, 1), "each copy's minute schedule ran in that copy")

		spec.ok(node:put(`/api/apps/{q}/secrets/S`, { value = "dev-secret" }).status < 300)
		-- the change reaches the loaded VMs in the background: wait for it, then check the twin
		spec.ok(node:wait_app(q, function(r)
			return r.text == "dev-secret"
		end, "/secret") ~= nil, "the dev copy serves its secret")
		spec.eq(node:app(app, "/secret").text, "none")

		-- a new revision, a rollback and a grant change in the namespace leave the default app alone
		local prodRevision = node:get("/api/apps").data.apps[app]
		local first = node:get("/api/apps").data.apps[q]
		spec.eq(node:deploy(q, { ["main.luau"] = helpers.echo_app("dev two") }, { apis = DATA_APIS }).status, 201)
		spec.ok(node:wait_app(q, function(r)
			return r.text == "dev two"
		end) ~= nil)
		spec.eq(node:post(`/api/apps/{q}/rollback`, { revision = first }).status, 200)
		spec.eq(node:delete(`/api/apps/{q}/grants/neocloud:env`).status, 200)
		spec.eq(node:get("/api/apps").data.apps[app], prodRevision)
		spec.eq(#node:get(`/api/apps/{app}/deployments`).data.revisions, 1)
		spec.ok(table.find(node:get(`/api/apps/{app}/grants`).data.granted, "neocloud:env") ~= nil)

		spec.eq(node:delete(`/api/apps/{q}`).status, 200)
		spec.ok(node:wait_app(q, function(r)
			return r.status == 404
		end, nil, 10) ~= nil)
		spec.eq(node:app(app).text, "prod")
		spec.eq(node:app(app, "/kv").text, "prod")
		spec.eq(node:app(app, "/cache").text, "prod", "deleting the dev copy leaves the default copy's cache")
		spec.eq(rows(app), { { v = "prod" } })
		local role = "nc_app_" .. string.gsub(app, "%-", "_")
		local left = psql(node, `select count(*) from pg_roles where rolname = '{role}'`)
		if left ~= nil then
			spec.eq(left, "1", "the default app keeps its SQL role")
			spec.eq(psql(node, `select count(*) from pg_roles where rolname = 'nc_app_{ns}~{(string.gsub(app, "%-", "_"))}'`), "0")
		end
	end)

	spec.test("an app names other apps within its own namespace", { story = STORY, ac = 4 }, function(t)
		-- In dev, kv://apps/registry is the registry of dev~apps, a share with agents is a share with dev~agents, and a share
		-- of "*" reaches every app in dev and no app outside it. The same holds for resource_allowlist patterns.
		local node = t.node()
		local ns, other = namespace(), namespace()
		local owner, consumer = node:unique("owner"), node:unique("agents")
		deployOwner(spec, node, qualified(ns, owner), owner, consumer, "dev")
		deployOwner(spec, node, owner, owner, consumer, "prod")
		for _, c in { qualified(ns, consumer), consumer, qualified(other, consumer) } do
			deployConsumer(spec, node, c, owner)
		end
		local inNs = qualified(ns, consumer)
		spec.eq(node:app(inNs, "/registry").text, "dev")
		spec.eq(node:app(inNs, "/catalog").text, "dev")
		spec.eq(node:app(inNs, "/named").text, `kv://{owner}/registry`, "an app is shown the URI it wrote")
		spec.eq(node:app(consumer, "/registry").text, "prod")
		spec.eq(node:app(consumer, "/catalog").text, "prod")
		local elsewhere = node:app(qualified(other, consumer), "/registry")
		spec.ok(elsewhere.status == 403 and spec.contains(elsewhere.error, `{owner} isn't deployed`), elsewhere)
		spec.hasnt(elsewhere.error, "~")

		-- "*" and the share list of an app that exists only in the namespace reach no app outside it
		local lone = node:unique("lone")
		deployOwner(spec, node, qualified(ns, lone), lone, consumer, "only-dev")
		deployConsumer(spec, node, consumer .. "-b", lone)
		local outside = node:app(consumer .. "-b", "/registry")
		spec.ok(outside.status == 403 and spec.contains(outside.error, "isn't deployed"), outside)
		local reader = qualified(ns, consumer .. "-b")
		deployConsumer(spec, node, reader, lone)
		spec.eq(node:app(reader, "/registry").text, "only-dev")
		local notListed = node:app(reader, "/catalog")
		spec.ok(notListed.status == 403 and spec.contains(notListed.error, "doesn't share"), notListed)

		-- an app can't name another namespace
		local escape = node:unique("escape")
		local r = node:deploy(escape, { ["main.luau"] = spec.replace(CONSUMER, "OWNER", `{ns}~{owner}`) }, {
			resource_allowlist = { `kv://{ns}~{owner}/*` },
		})
		spec.eq(r.status, 400, r)

		-- a provider in the namespace that fails to load is named bare in what its caller is shown
		local broken = node:unique("broken")
		spec.eq(node:deploy(qualified(ns, broken), { ["main.luau"] = 'error("broken on purpose")\n' }, {
			apis = HTTP,
			exports = { hello = { share = "*" } },
		}).status, 201)
		local callerCode = routed(
			`  local ok, err = pcall(function() return require("ipc://{broken}/hello")() end)\n  return if ok then "called" else tostring(err)`
		)
		spec.eq(node:deploy(qualified(ns, broken .. "-caller"), { ["main.luau"] = callerCode }, {
			resource_allowlist = { `ipc://{broken}/hello` },
		}).status, 201)
		local failure = node:app(qualified(ns, broken .. "-caller")).text
		spec.ok(spec.contains(failure, broken) and spec.contains(failure, "failed to load"), failure)
		spec.hasnt(failure, "~")

		-- a reference holds a deletion back within its namespace only
		local held = node:delete(`/api/apps/{qualified(ns, lone)}`)
		spec.ok(held.status == 409 and spec.contains(held.error, reader), held)
	end)

	spec.test("a namespace's listener serves its apps by their bare names", { story = STORY, ac = 5 }, function(t)
		-- --namespace-listen <ns>=<address> (NEOCLOUD_NAMESPACE_LISTEN, comma-separated): /apps/<app>/..., previews and host
		-- names reach that namespace's apps, so absolute links stay inside it; no console, control API or MCP there. The main
		-- listener reaches a namespaced app at /apps/<ns>~<app>/.
		local ns, other = namespace(), namespace()
		local port, otherPort = helpers.free_port(), helpers.free_port()
		local bind = helpers.bind_host() -- inside the node's container on the docker target, published as the same port
		-- on the local target a third namespace is bound to port 0: the system picks its port (a container can't publish 0)
		local zero = namespace()
		-- `other` is given a public URL, where people reach its listener
		local listen = `{ns}={bind}:{port},{other}={bind}:{otherPort}=http://127.0.0.1:{otherPort}/`
		if not target.isDocker() then
			listen ..= `,{zero}=127.0.0.1:0`
		end
		local n = t.fresh_node("spec-namespaces", {
			args = { "--app-domain", "spec.test" },
			env = { NEOCLOUD_NAMESPACE_LISTEN = listen },
			publish = { port, otherPort },
		})
		local base, otherBase = `http://127.0.0.1:{port}`, `http://127.0.0.1:{otherPort}`
		local at = function(url, path, headers)
			return n:request("GET", path, { base = url, token = false, headers = headers })
		end
		local app = n:unique("todos")
		local q = qualified(ns, app)
		local site = routed(`  if req.path == "/next" then return "WHO next" end\n  return "WHO <a href='/apps/{app}/next'>next</a>"`)
		local prod = n:deploy(app, { ["main.luau"] = spec.replace(site, "WHO", "prod") })
		spec.eq(prod.status, 201, prod)
		local dev = n:deploy(q, { ["main.luau"] = spec.replace(site, "WHO", "dev") })
		spec.eq(dev.status, 201, dev)

		local page = at(base, `/apps/{app}/`)
		spec.ok(page.status == 200 and spec.startswith(page.text, "dev"), page)
		local link = string.match(page.text, "href='([^']+)'")
		spec.eq(at(base, link).text, "dev next", "an app's absolute link stays in its namespace")
		spec.eq(n:app(app, "/next").text, "prod next")
		spec.eq(n:app(q, "/next").text, "dev next")
		spec.eq(at(base, "/", { host = `{app}.spec.test` }).text, page.text)

		-- each deploy's preview reaches its own revision: the default app's host name, the namespace's listener, and for a
		-- namespace with no listener of its own, the main listener's /apps/<ns>~<app>@<revision>/
		local defaultHost = string.match(prod.data.preview, "^http://([^/]+)/$")
		spec.eq(defaultHost, `{prod.data.revision}.{app}.spec.test`, prod.data.preview)
		spec.eq(n:request("GET", "/next", { token = false, headers = { host = defaultHost } }).text, "prod next")
		-- a namespaced revision's host name, on its namespace's listener by the port it is bound to
		spec.eq(dev.data.preview, `http://{dev.data.revision}.{app}.spec.test:{port}/`)
		local follow = function(preview: string, path: string)
			local host, listenerPort = string.match(preview, "^http://([^/:]+):(%d+)/$")
			return n:request("GET", path, { base = `http://127.0.0.1:{listenerPort}`, token = false, headers = { host = host } })
		end
		spec.eq(follow(dev.data.preview, "/next").text, "dev next", "followed " .. dev.data.preview)
		local listeners = n:get("/api/platform").data.namespaces
		spec.ok(listeners[ns].port == port and listeners[ns].url == nil, listeners)
		spec.ok(listeners[other].port == otherPort and listeners[other].url == `http://127.0.0.1:{otherPort}`, listeners)
		local public = n:deploy(qualified(other, app), { ["main.luau"] = spec.replace(site, "WHO", "public") })
		spec.eq(public.data.preview, `http://127.0.0.1:{otherPort}/apps/{app}@{public.data.revision}/`)
		spec.eq(helpers.http("GET", public.data.preview .. "next").text, "public next", "followed " .. public.data.preview)
		if not target.isDocker() then
			local picked = n:deploy(qualified(zero, app), { ["main.luau"] = spec.replace(site, "WHO", "zero") })
			local pickedPort = string.match(picked.data.preview, ":(%d+)/$")
			spec.ok(pickedPort ~= nil and pickedPort ~= "0", picked.data.preview)
			spec.eq(tonumber(pickedPort), n:get("/api/platform").data.namespaces[zero].port)
			spec.eq(follow(picked.data.preview, "/next").text, "zero next", "followed " .. picked.data.preview)
		end
		local third = qualified(namespace(), app)
		local unlisted = n:deploy(third, { ["main.luau"] = spec.replace(site, "WHO", "third") })
		spec.eq(unlisted.data.preview, `/apps/{third}@{unlisted.data.revision}/`)
		spec.eq(n:request("GET", unlisted.data.preview .. "next", { token = false }).text, "third next")

		-- `neocloud deploy` prints where the app answers: on its namespace's listener, by the bare name
		local folder = helpers.write_tree(t:tmp() .. "/cli-site", {
			["main.luau"] = spec.replace(site, "WHO", "cli"),
			["neocloud.json"] = '{"apis": ["neocloud:http"]}',
		})
		local toPublic = n:cli({ "deploy", folder, "--app", `{other}~{app}-cli`, "--grant-declared" })
		local printed = `http://127.0.0.1:{otherPort}/apps/{app}-cli/`
		spec.ok(toPublic.returncode == 0 and spec.contains(toPublic.stdout, printed), toPublic)
		spec.ok(spec.startswith(helpers.http("GET", printed).text, "cli"), "the printed URL serves the app")
		local toPort = n:cli({ "deploy", folder, "--app", `{ns}~{app}-cli`, "--grant-declared" })
		spec.ok(toPort.returncode == 0 and spec.contains(toPort.stdout, `:{port}/apps/{app}-cli/`), toPort)
		if not target.isDocker() then
			-- the command line reaches the node at its own address here, so the printed URL is this machine's
			local url = string.match(toPort.stdout, "(http://127%.0%.0%.1:%d+/apps/[^%s]+)")
			spec.ok(url ~= nil and spec.startswith(helpers.http("GET", url).text, "cli"), toPort.stdout)
		end

		local revision = n:get("/api/apps").data.apps[q]
		spec.eq(at(base, `/apps/{app}@{revision}/next`).text, "dev next")
		spec.eq(at(base, "/next", { host = `{revision}.{app}.spec.test` }).text, "dev next")
		spec.eq(n:app(`{q}@{revision}`, "/next").text, "dev next")

		for _, path in { "/api/projects", "/api/healthz", "/console/", `/apps/{q}/` } do
			spec.eq(at(base, path).status, 404, path)
		end
		local mcp = n:request("POST", "/mcp", { base = base, token = false, json = { jsonrpc = "2.0", id = 1, method = "tools/list" } })
		spec.eq(mcp.status, 404, mcp)
		spec.eq(at(base, "/").status, 404, "no console to redirect to")
		spec.eq(at(otherBase, `/apps/{app}-elsewhere/`).status, 404, "another namespace has no such app")
		spec.eq(at(otherBase, `/apps/{app}/next`).text, "public next", "the other namespace serves its own copy")
	end)

	spec.test("a catalog release's preview reaches the namespaced revision", { story = STORY, ac = 5 }, function(t)
		-- A catalog release's preview reaches the new revision of a namespaced app (this node gives the namespace no listener
		-- of its own: the main listener's /apps/<ns>~<app>@<revision>/), whether the release is built or reused.
		local source_node, hosts = t.source_node(), t.hosts()
		hosts:publish("v1.0.0", { ["nsrel-1.0.0.tar.gz"] = helpers.app_archive("v1.0.0") })
		local ns, app = namespace(), source_node:unique("nsrel")
		local q = qualified(ns, app)
		local body = { kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps", asset = "nsrel-*" }
		spec.eq(source_node:put(`/api/apps/{q}/source`, body).status, 200)
		spec.eq(source_node:post(`/api/apps/{q}/source/releases/v1.0.0/accept`).status, 201)
		local follow = function(answer)
			spec.ok(type(answer.preview) == "string" and spec.startswith(answer.preview, `/apps/{q}@`), answer)
			return source_node:request("GET", answer.preview, { token = false })
		end
		local previewed = source_node:post(`/api/apps/{q}/source/releases/v1.0.0/preview`)
		spec.ok(previewed.status < 300, previewed)
		spec.eq(follow(previewed.data).text, "v1.0.0")
		local deployed = source_node:post(`/api/apps/{q}/source/releases/v1.0.0/deploy`)
		spec.ok(deployed.status < 300, deployed)
		spec.eq(follow(deployed.data).text, "v1.0.0", "a reused release answers with its preview too")
	end)

	spec.test("a preview serves its own revision, never the one live before it", { story = STORY, ac = 5 }, function(t)
		-- The live path keeps serving the last revision that loaded; a preview names one revision, so a new revision
		-- that fails to load answers its failure at its preview rather than the revision before it.
		local node = t.node()
		local q = qualified(namespace(), node:unique("pinned"))
		spec.eq(node:deploy(q, { ["main.luau"] = helpers.echo_app("good") }).status, 201)
		spec.ok(node:wait_app(q, function(r)
			return r.text == "good"
		end) ~= nil)
		local broken = node:deploy(q, { ["main.luau"] = 'error("broken on purpose")\n' })
		spec.eq(broken.status, 201, broken)
		spec.eq(node:app(q).text, "good", "the live path keeps the revision that loaded")
		local preview = node:request("GET", broken.data.preview, { token = false })
		spec.ok(preview.status == 502 and spec.contains(preview.error, "broken on purpose"), preview)
	end)

	spec.test("stopping a node lets a namespace listener's requests in flight finish", { story = STORY, ac = 5 }, function(t)
		-- A node stopped with Ctrl-C or SIGTERM lets the requests in flight on every listener finish before it exits.
		local ns, port = namespace(), helpers.free_port()
		local n = t.fresh_node("spec-namespace-drain", {
			env = { NEOCLOUD_NAMESPACE_LISTEN = `{ns}={helpers.bind_host()}:{port}` },
			publish = { port },
		})
		local app = n:unique("slow")
		local code = routed([[
  if req.path == "/slow" then kv.put("entered", "yes") task.wait(3) return "drained" end
  if req.path == "/entered" then return kv.get("entered") or "no" end
  return "ready"]], 'local task = require("@neoc/task")\nlocal kv = require("neocloud:kv")')
		local r = n:deploy(qualified(ns, app), { ["main.luau"] = code }, { apis = { "neocloud:http", "neocloud:kv", "@neoc/task" } })
		spec.eq(r.status, 201, r)
		local base = `http://127.0.0.1:{port}`
		spec.eq(n:request("GET", `/apps/{app}/`, { base = base, token = false }).text, "ready", "the app is loaded")
		local inFlight = helpers.submit(function()
			return n:request("GET", `/apps/{app}/slow`, { base = base, token = false, timeout = 30 })
		end)
		-- stop the node only once the handler is running
		spec.ok(helpers.until_(function()
			return n:request("GET", `/apps/{app}/entered`, { base = base, token = false }).text == "yes" or nil
		end, 20, 0.1), "the slow handler started")
		spec.ok(not inFlight:done(), "the request is still in flight when the node is stopped")
		n:send_signal("TERM")
		local answer = inFlight:result(30)
		spec.ok(answer.status == 200 and answer.text == "drained", answer)
		spec.eq(n:wait_exit(30), 0, "the node exits cleanly once it has drained")
	end)

	spec.test("an app cannot tell which namespace it runs in", { story = STORY, ac = 6 }, function(t)
		-- An app cannot tell which namespace it runs in: neocloud:node's app() is the unqualified name, neocloud:node offers
		-- no namespace, and the same code answers the same in every namespace.
		local node = t.node()
		local ns, app = namespace(), node:unique("whoami")
		-- the module @neoc/json is not granted: its refusal is the same text in both namespaces
		local code = 'local node = require("neocloud:node")\n'
			.. 'require("neocloud:http").on_request(function()\n'
			.. '  local _, refused = pcall(require, "@neoc/json")\n'
			.. '  return node.app() .. "|" .. type(node.namespace) .. "|" .. tostring(refused)\n'
			.. 'end)\n'
		for _, a in { app, qualified(ns, app) } do
			spec.eq(node:deploy(a, { ["main.luau"] = code }, { apis = { "neocloud:http", "neocloud:node" } }).status, 201)
		end
		local plain, inNamespace = node:app(app).text, node:app(qualified(ns, app)).text
		spec.ok(spec.startswith(plain, `{app}|nil|`) and spec.contains(plain, "@neoc/json"), plain)
		spec.eq(inNamespace, plain, "the same answer as the default namespace")
		spec.hasnt(inNamespace, "~")
	end)

	spec.test("a deploy whose sql role postgres would cut is refused before it is stored", { story = STORY, ac = 7 }, function(t)
		-- A deploy is refused, before anything is stored, when the qualified name would make the app's SQL login role, or a
		-- role of one of its named databases, longer than Postgres allows (63 bytes).
		local node = t.node()
		local long = string.sub(node:unique("long") .. string.rep("x", 48), 1, 48)
		local q = `abcdefghijklmnop~{long}`
		local r = node:deploy(q)
		spec.ok(r.status == 400 and spec.contains(r.error, "63"), r)
		spec.eq(node:get(`/api/apps/{q}/deployments`).data, { revisions = {} })
		spec.eq(project(node, q), nil)

		local short = qualified(namespace(), node:unique("db"))
		local named = node:deploy(short, nil, { resources = { sql = { [string.rep("d", 48)] = obj({}) } } })
		spec.ok(named.status == 400 and spec.contains(named.error, "63"), named)
		spec.eq(node:get(`/api/apps/{short}/deployments`).data, { revisions = {} })
		spec.eq(node:deploy(short, nil, { resources = { sql = { ledger = obj({}) } } }).status, 201)
		spec.eq(node:deploy(long).status, 201, "the same name fits in the default namespace")
	end)
end
