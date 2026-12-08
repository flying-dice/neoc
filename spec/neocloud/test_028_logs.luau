--!nocheck
-- Story 028: See an app's logs and send them elsewhere (the adapter half is in test_036_adapters).

local helpers = require("./helpers")
local target = require("../harness/target")
local proc = require("../harness/proc")

local STORY = { "neocloud", "028" }
local PRINTER = helpers.routed(
	[==[
  if req.path == "/print" then print("printed " .. req.path) return "ok" end
  if req.path == "/warn" then require("@neoc/log").new({}):warn("a warning from the app") return "ok" end
  if req.path == "/long" then print(string.rep("x", 20000)) return "ok" end
  if req.path == "/boom" then error("boom") end]==],
	"local _ = 0"
)
local APIS = { "neocloud:http", "@neoc/log" }
local HEX8 = string.rep("[0-9a-f]", 8)

-- the module-scoped `app` fixture of the Python file: deployed once, on first use
local appName: string? = nil
local function app(t: any): string
	if appName == nil then
		local node = t.node()
		local name = node:unique("logs")
		local r = node:deploy(name, { ["main.luau"] = PRINTER }, { apis = APIS })
		assert(r.status == 201, tostring(r))
		appName = name
	end
	return appName :: string
end

return function(spec)
	spec.test("the logs command prints the newest lines and follows", { story = STORY, ac = 1 }, function(t)
		-- `neocloud logs <app> -f` streams that app's logs.
		local node, name = t.node(), app(t)
		node:app(name, "/print")
		spec.ok(node:wait_log(name, "printed /print", nil, nil))
		local out = node:cli({ "logs", name })
		spec.ok(out.returncode == 0 and spec.contains(out.stdout, "printed /print"), out)
		local bg = proc.spawn({ node.binary, "logs", name, "-f", "--url", node.url }, { env = helpers.clean_env() })
		t:cleanup(function()
			if proc.alive(bg) then
				proc.signal(bg, "KILL")
			end
		end)
		local function seen(): string
			return proc.stdout(bg) .. proc.stderr(bg)
		end
		proc.sleep(1.5)
		node:app(name, "/warn")
		spec.ok(
			helpers.until_(function()
				return spec.contains(seen(), "a warning from the app")
			end, 10),
			seen()
		)
		proc.signal(bg, "TERM")
		spec.ok(proc.wait(bg, 10) ~= nil, "`neocloud logs -f` did not stop on SIGTERM within 10 s")
	end)

	spec.test("deploys rollbacks and dead letters are logged for the app", { story = STORY, ac = 2 }, function(t)
		-- Deploys, rollbacks, dead letters, failed cron runs and each catalog step are logged for the app.
		local node = t.node()
		local name = node:unique("events")
		local code = helpers.routed(
			'return "x"',
			'require("neocloud:queue").on_message("q", function() error("bad message") end)'
		)
		local opts = { apis = { "neocloud:http", "neocloud:queue" }, queues = { q = { max_retries = 0 } } }
		local a = node:deploy(name, { ["main.luau"] = code }, opts).data.revision
		local b = node:deploy(name, { ["main.luau"] = code .. "\n-- b" }, opts).data.revision
		node:post(`/api/apps/{name}/rollback`, { revision = a })
		node:post(`/api/apps/{name}/queues/q/messages`, { body = { x = 1 } })
		node:post(`/api/apps/{name}/grants/%40neoc%2Fjson`)
		local a8, b8 = string.sub(a, 1, 8), string.sub(b, 1, 8)
		spec.ok(node:wait_log(name, "deployed " .. a8) and node:wait_log(name, "deployed " .. b8))
		spec.ok(node:wait_log(name, function(m)
			return string.find(m, a8 .. ".*roll") ~= nil or string.find(m, "roll.*" .. a8) ~= nil
		end))
		spec.ok(node:wait_log(name, "dead", 20), node:log_text(name))
		spec.ok(node:wait_log(name, function(m)
			return spec.contains(m, "added to the grants: @neoc/json")
		end))
		spec.ok(node:wait_log(name, "loaded " .. HEX8 .. " on this node"))
	end)

	spec.test("each catalog step is logged for the app", { story = STORY, ac = 2 }, function(t)
		-- ...each catalog step (found, downloaded, held, accepted, deployed, loaded) is logged for the app.
		local source_node, hosts = t.source_node(), t.hosts()
		hosts:publish("v1.0.0", { ["cat-1.0.0.tar.gz"] = helpers.app_archive("v1.0.0") })
		local name = source_node:unique("catlog")
		source_node:put(`/api/apps/{name}/source`, {
			kind = "github",
			url = hosts.gh_origin,
			token = helpers.FakeHosts.GH_TOKEN,
			location = "acme/apps",
			asset = "cat-*",
		})
		source_node:post(`/api/apps/{name}/source/releases/v1.0.0/accept`)
		source_node:app(name)
		for _, pattern in {
			"found release v1%.0%.0",
			"downloaded the archive of release v1%.0%.0",
			"waits for approval",
			"deployed " .. HEX8 .. " %(accepted release v1%.0%.0%)",
			"loaded " .. HEX8 .. " on this node",
		} do
			spec.ok(source_node:wait_log(name, pattern), `{pattern}\n{source_node:log_text(name)}`)
		end
	end)

	spec.test("secret values are never logged", { story = STORY, ac = 4 }, function(t)
		-- Secret values are never logged (the platform never writes one).
		local node, name = t.node(), app(t)
		local value = "TOPSECRET-VALUE-9f3a"
		node:put(`/api/apps/{name}/secrets/K`, { value = value })
		node:put(`/api/apps/{name}/secrets/K`, { value = value .. "2" })
		node:delete(`/api/apps/{name}/secrets/K`)
		node:cli({ "secret", "set", name, "CLI_K", value })
		node:app(name, "/boom")
		proc.sleep(2)
		spec.ok(node:wait_log(name, "boom", nil, { level = "error" }))
		spec.hasnt(node:log_text(name, { limit = "1000" }), value, "the app's log has a secret value")
		spec.hasnt(node:log(), value, "the node's own output has a secret value")
	end)

	spec.test("logs can be filtered by level and by position", { story = STORY, ac = 5 }, function(t)
		-- Logs ... can be filtered by level (matching exactly one level).
		local node, name = t.node(), app(t)
		node:app(name, "/print")
		node:app(name, "/warn")
		node:app(name, "/boom")
		spec.ok(node:wait_log(name, "boom", nil, { level = "error" }))
		local warns = node:logs(name, { level = "warn", limit = "200" })
		spec.ok(#warns > 0)
		for _, l in warns do
			spec.eq(l.level, "warn", l)
		end
		local errors = node:logs(name, { level = "error", limit = "200" })
		spec.ok(#errors > 0)
		for _, l in errors do
			spec.eq(l.level, "error", l)
		end
		local everything = node:logs(name, { limit = "1000" })
		local levels = {}
		for _, l in everything do
			levels[l.level] = true
		end
		spec.ok(levels.info and levels.warn and levels.error, levels)
		local first = everything[1].id
		local after = node:logs(name, { after = tostring(first), limit = "1000" })
		for _, l in after do
			spec.ok(l.id > first, l)
		end
		spec.eq(#after, #everything - 1)
		spec.ok(#node:logs(name, { limit = "2" }) == 2 and #node:logs(name, { limit = "99999" }) <= 1000)
	end)

	spec.test("logs are kept for seven days", { story = STORY, ac = 5 }, function(t)
		-- The sweeper removes entries older than seven days while keeping more recent entries.
		if not target.isDocker() then
			t:skip("The retention check backdates its own fixture rows in a disposable Compose database")
		end
		local node = t.fresh_node("spec-log-retention")
		local name = node:unique("retained")
		local source = helpers.routed('print(req.path) return "logged"', "")
		spec.eq(node:deploy(name, { ["main.luau"] = source }, { apis = helpers.HTTP }).status, 201)
		for _, path in { "/older-than-seven-days", "/within-seven-days" } do
			spec.eq(node:app(name, path).text, "logged")
			spec.ok(node:wait_log(name, function(m)
				return spec.contains(m, path)
			end))
		end
		node:stop()
		for _, pair in { { "/older-than-seven-days", "7 days 1 hour" }, { "/within-seven-days", "6 days 23 hours" } } do
			spec.eq(
				node.stack:psql(
					`UPDATE logs SET at = now() - interval '{pair[2]}' WHERE app = '{name}' AND message = '{pair[1]}'`
				),
				"UPDATE 1"
			)
		end
		node:start()
		spec.ok(helpers.until_(function()
			return node.stack:psql(`SELECT count(*) FROM logs WHERE app = '{name}' AND message = '/older-than-seven-days'`) == "0"
		end, 40))
		local messages = {}
		for _, line in node:logs(name) do
			messages[line.message] = true
		end
		spec.ok(messages["/within-seven-days"] and not messages["/older-than-seven-days"], messages)
	end)

	spec.test("a log line is cut at 8192 bytes", { story = STORY, ac = 6 }, function(t)
		-- A log line is cut at 8,192 bytes; delivery is best-effort and is never on a request's path.
		local node, name = t.node(), app(t)
		local began = proc.clock()
		local r = node:app(name, "/long")
		spec.ok(r.text == "ok" and proc.clock() - began < 2, "a request never waits for log delivery")
		local line = node:wait_log(name, "xxxxxxxx")
		spec.ok(line ~= nil)
		spec.ok(#line > 8000 and #line <= 8192 + 16, #line)
	end)
end
