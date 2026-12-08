--!nocheck
-- Fixtures for the NeoCloud suite (port of spec/neocloud/conftest.py). Black box: the binary, its HTTP surface and its
-- command line. A test reads them off `t` as plain function calls (made on first use; session ones are shared by the run):
--
--   t.neocloud_bin()   the binary under test: NEOCLOUD_BIN, else `cargo build -p neocloud` (console build skipped). With
--                      `--target docker`: a script that runs the neocloud image, and every node is a container of a Compose
--                      stack of its own (neocloud/dockernode.luau, harness/stack.luau).
--   t.scratch()        a session scratch folder for node data directories (path string)
--   t.node()           one scratch node (embedded Postgres, open API, node name `spec-a`) shared by the whole session.
--                      Tests use unique app names (`node:unique("kv")`), so they do not disturb each other.
--   t.node_b()         a second node on `node`'s database (a cluster of two, `spec-b`).
--   t.auth_node()      a node that requires an API token (`auth_node.token`).
--   t.limits_node()    small budgets (1 s call, 16 MiB heap, 1 VM per app, 4 s idle eviction, app domain `spec.test`).
--   t.native_lib()     a folder with the native fixture module (hello_native, plus a broken one) built from crates/neoc-module.
--   t.native_node()    a node whose LUA_CPATH names `native_lib` (no longer read, NEOC-728).
--   t.source_node()    a node that polls releases every 10 s; use with `t.hosts()`.
--   t.hosts()          a FakeHosts (GitHub-shaped and GitLab-shaped release hosts), one per test, closed afterwards.
--   t.cron_run()       { app, rows } of an app with a `* * * * *` schedule loaded on both nodes and one occurrence run.
--   t.fresh_node(name?, kw?)   a node of its own, started, stopped when the test ends (restarts, flags, signals).
--                      kw = { args=, env=, token=, database_url=, data_dir=, name_flag=, listen_host=, native_modules= }
--   and, from the neoc fixtures (harness/fixtures.luau): t.sandbox(), t.neoc_bin(), t:tmp() ...
--
-- Tests are `spec.test(name, { story = { "neocloud", "<id>" }, ac = <n> }, function(t) ... end)`. Console stories test the API
-- behind each screen; the screens themselves are covered by spec/neocloud/ui (still Python/Playwright, not ported).
--
-- A pytest `scope="module"` fixture becomes a lazily made local of the spec file (`local appName; local function app(t) ... end`).

local spec = require("../harness/spec")
local proc = require("../harness/proc")
local target = require("../harness/target")
local native = require("../harness/native")
local dockerrun = require("../harness/dockerrun")
local harness = require("../harness/fixtures") -- the neoc fixtures (t.sandbox(), ...) and `ready`
local helpers = require("./helpers")

local M = {}

local function sessionDir(name: string): string
	local dir = `{proc.scratch()}/session/{name}`
	proc.mkdirp(dir)
	return dir
end

spec.onExit(function()
	helpers.stop_all()
end)

local neocloudBin = spec.session(function()
	harness.ready()
	if proc.windows then
		error({ skip = "the NeoCloud suite assumes a POSIX system" }, 0)
	end
	if target.isDocker() then
		return dockerrun.writeWrapper(sessionDir("neocloud-bin") .. "/neocloud", target.image("neocloud"), target.basetemp(), nil, nil, "/tmp")
	end
	return helpers.build_neocloud()
end)

local scratch = spec.session(function()
	return sessionDir("neocloud")
end)

--- A node that cannot start is a failure of the product, not of the test.
local function startNode(name: string, kw: any?): any
	local n = helpers.Node.new(neocloudBin(), scratch(), name, kw)
	n:start()
	spec.onExit(function()
		n:dispose()
	end)
	return n
end

local node = spec.session(function()
	return startNode("spec-a")
end)

local nodeB = spec.session(function()
	return startNode("spec-b", { database_url = node():database() })
end)

local authNode = spec.session(function()
	return startNode("spec-auth", { token = "spec-secret-token" })
end)

local limitsNode = spec.session(function()
	return startNode("spec-limits", {
		args = {
			"--call-budget-ms", "1000", "--vm-memory-mb", "16", "--pool-size", "1", "--idle-evict-secs", "4",
			"--poll-secs", "1", "--app-domain", "spec.test",
		},
	})
end)

local nativeLib = spec.session(function()
	local root = sessionDir("neocloud-native")
	local libs = native.nativeLibs(root)
	libs:build("good", nil)
	local d = root .. "/modules"
	proc.mkdirp(d)
	proc.copy(libs:good(), `{d}/hello_native.{native.ext()}`)
	proc.write(d .. "/hello_native.json", '{"summary": "Greets people, natively"}')
	proc.write(`{d}/broken.{native.ext()}`, "this is not a shared library")
	return d
end)

local nativeNode = spec.session(function()
	return startNode("spec-native", { native_modules = nativeLib() })
end)

local sourceNode = spec.session(function()
	return startNode("spec-source", { args = { "--source-poll-secs", "10" } })
end)

M.CRON_APP = [[
local http = require("neocloud:http")
local cron = require("neocloud:cron")
local sql = require("neocloud:sql")
local node = require("neocloud:node")
sql.exec("CREATE TABLE IF NOT EXISTS runs (expr text, at text, node text)")
cron.on_schedule(function(expression, scheduled_time)
  sql.exec("INSERT INTO runs VALUES ($1, $2, $3)", { expression, tostring(scheduled_time), node.name() })
  error("cron boom")
end)
http.on_request(function() return "up" end)
]]

--- An app with a `* * * * *` schedule loaded on both nodes, waited on until one occurrence has run (up to a minute).
local cronRun = spec.session(function()
	local a, b = node(), nodeB()
	local app = a:unique("cron")
	local r = a:deploy(app, { ["main.luau"] = M.CRON_APP }, {
		apis = { "neocloud:http", "neocloud:cron", "neocloud:sql", "neocloud:node" },
		crons = { "* * * * *" },
	})
	assert(r.status == 201, tostring(r))
	for _, n in { a, b } do
		assert(helpers.until_(function()
			return n:app(app).status == 200
		end, 20), "the cron app did not load on " .. n.name)
	end
	local function rows()
		local data = a:post(`/api/apps/{app}/sql`, { sql = "select expr, at, node from runs order by at" }).data
		local out = if type(data) == "table" then data.rows else nil
		return if out and #out > 0 then out else nil -- python: an empty list is falsy
	end
	assert(helpers.until_(rows, 100, 1.0), "no cron occurrence ran within 100 s")
	proc.sleep(4) -- a second claimant would have run by now
	return { app = app, rows = rows() }
end)

spec.provide("neocloud_bin", function()
	return neocloudBin()
end)
spec.provide("scratch", function()
	return scratch()
end)
spec.provide("node", function()
	return node()
end)
spec.provide("node_b", function()
	node()
	return nodeB()
end)
spec.provide("auth_node", function()
	return authNode()
end)
spec.provide("limits_node", function()
	return limitsNode()
end)
spec.provide("native_lib", function(t)
	if not native.supported() then
		t:skip("dynamic native modules are supported on Linux and macOS only (vault decision 009)")
	end
	return nativeLib()
end)
spec.provide("native_node", function(t)
	if not native.supported() then
		t:skip("dynamic native modules are supported on Linux and macOS only (vault decision 009)")
	end
	return nativeNode()
end)
spec.provide("source_node", function()
	return sourceNode()
end)
spec.provide("cron_run", function()
	return cronRun()
end)
spec.provide("hosts", function(t)
	local h = helpers.FakeHosts.new()
	t:cleanup(function()
		h:close()
	end)
	return h
end)
spec.provideFactory("fresh_node", function(t, name: string?, kw: any?)
	local n = helpers.Node.new(neocloudBin(), t:tmp(), name or "spec-fresh", kw)
	t:cleanup(function()
		n:dispose()
	end)
	n:start()
	return n
end)

return M
