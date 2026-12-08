--!nocheck
-- Story 038: Delete an app. Criteria 1 and 3 are specified in crates/neocloud/features/038-*.feature; what stays here
-- needs Postgres inspected (2), a second node (4) or the command line (5). The console's action is covered by the console's stories.

local helpers = require("./helpers")

local STORY = { "neocloud", "038" }
local HTTP, app_archive, psql, routed, until_ = helpers.HTTP, helpers.app_archive, helpers.psql, helpers.routed, helpers.until_
local APIS = { "neocloud:http", "neocloud:kv", "neocloud:sql", "neocloud:queue", "neocloud:cache", "neocloud:env", "@neoc/json" }

local CODE = routed(
	[[
  if req.path == "/seed" then
    kv.put("k", { v = 1 })
    named:put("n", { v = 2 })
    cache.set("c", "1")
    sql.exec("CREATE TABLE IF NOT EXISTS t (v int)")
    sql.exec("INSERT INTO t VALUES (7)")
    return "seeded"
  end
  if req.path == "/read" then
    local ok, rows = pcall(function() return sql.query("SELECT count(*)::int AS n FROM t") end)
    if not ok then return "no table" end
    return rows
  end]],
	[[
local kv = require("neocloud:kv")
local named = require("kv://RESOURCE_OWNER/named")
local sql = require("neocloud:sql")
local cache = require("neocloud:cache")
require("neocloud:queue").on_message("jobs", function() error("keep it dead") end)]]
)

local function seeded(spec, node, name)
	local r = node:deploy(name, { ["main.luau"] = spec.replace(CODE, "RESOURCE_OWNER", name) }, {
		apis = APIS,
		resource_allowlist = { `kv://{name}/named` },
		queues = { jobs = { max_retries = 0 } },
		resources = { kv = { named = helpers.obj({}) } },
		vars = { A = "1" },
	})
	spec.eq(r.status, 201, r)
	local seed = node:app(name, "/seed")
	spec.eq(seed.text, "seeded", seed)
	local s = node:put(`/api/apps/{name}/secrets/S`, { value = "shh" }).status
	spec.ok(s == 200 or s == 204, s)
	node:post(`/api/apps/{name}/queues/jobs/messages`, { body = { x = 1 } })
	spec.ok(until_(function()
		local dl = node:get(`/api/apps/{name}/queues`).data.dead_letters
		return if type(dl) == "table" and #dl > 0 then dl else nil
	end, 20) ~= nil)
end

return function(spec)
	spec.test("everything the app owned is removed", { story = STORY, ac = 2 }, function(t)
		-- Its revisions, grants and history, secrets, logs, KV (default and named), SQL schema and role, queues and dead
		-- letters, cache and catalog source are removed.
		local node = t.node()
		local name = node:unique("owned")
		seeded(spec, node, name)
		spec.ok(#node:history(name) > 0 and until_(function()
			local l = node:logs(name)
			return if #l > 0 then l else nil
		end, 10) ~= nil)
		local role = "nc_app_" .. string.gsub(name, "%-", "_")
		local before = psql(node, `select count(*) from pg_roles where rolname = '{role}'`)
		spec.eq(node:delete(`/api/apps/{name}`).status, 200)
		spec.eq(node:get(`/api/apps/{name}/deployments`).data, { revisions = {} })
		spec.ok(until_(function()
			return if #node:get(`/api/apps/{name}/logs`).data.lines == 0 then true else nil
		end, 8), "late log lines of the app stayed")
		spec.eq(node:get(`/api/apps/{name}/kv`).data.entries, {})
		spec.eq(node:get(`/api/apps/{name}/kv`, { params = { namespace = "named" } }).data.entries, {})
		spec.eq(node:get(`/api/apps/{name}/secrets`).data, { secrets = {} })
		if before ~= nil then
			spec.eq(before, "1")
			local sql = "select (select count(*) from pg_roles where rolname = '{r}') + (select count(*) from pg_namespace where nspname = '{r}')"
				.. " + (select count(*) from queue_messages where app = '{a}') + (select count(*) from dead_letters where app = '{a}')"
				.. " + (select count(*) from kv where app = '{a}' or app like '{a}.%') + (select count(*) from cache_strings where app = '{a}')"
				.. " + (select count(*) from app_grants where app = '{a}') + (select count(*) from grant_history where app = '{a}')"
				.. " + (select count(*) from secrets where app = '{a}') + (select count(*) from revisions where app = '{a}')"
				.. " + (select count(*) from sources where app = '{a}')"
			sql = spec.replace(spec.replace(sql, "{r}", role), "{a}", name)
			local counts = psql(node, sql)
			spec.eq(counts, "0", counts)
		end
	end)

	spec.test("the catalog source goes with the app", { story = STORY, ac = 2 }, function(t)
		-- ...and its catalog source and releases.
		local hosts = t.hosts()
		local n = t.source_node()
		hosts:publish("v1.0.0", { ["del-1.0.0.tar.gz"] = app_archive("v1.0.0") })
		local name = n:unique("sourced")
		n:put(`/api/apps/{name}/source`, { kind = "github", url = hosts.gh_origin, token = hosts.GH_TOKEN, location = "acme/apps", asset = "del-*" })
		n:post(`/api/apps/{name}/source/releases/v1.0.0/accept`)
		spec.eq(n:get(`/api/apps/{name}/source`).status, 200)
		spec.eq(n:delete(`/api/apps/{name}`).status, 200)
		spec.eq(n:get(`/api/apps/{name}/source`).status, 404)
	end)

	spec.test("every node stops serving a deleted app", { story = STORY, ac = 4 }, function(t)
		-- Every node stops serving it.
		local node, node_b = t.node(), t.node_b()
		local name = node:unique("both")
		seeded(spec, node, name)
		spec.eq(node_b:app(name, "/read").data[1].n, 1)
		spec.eq(node:delete(`/api/apps/{name}`).status, 200)
		for _, n in { node, node_b } do
			spec.ok(
				n:wait_app(name, function(r)
					return r.status == 404
				end, nil, 10) ~= nil,
				n.name
			)
		end
	end)

	spec.test("the command line and mcp delete too", { story = STORY, ac = 5 }, function(t)
		-- `neocloud apps rm <app>` and the MCP `delete_app` tool delete the same way (the command line takes `--force`).
		local node = t.node()
		local one, two = node:unique("cli"), node:unique("mcp")
		node:deploy(one, nil, { apis = HTTP })
		node:deploy(two, nil, { apis = HTTP })
		local out = node:cli({ "apps", "rm", one })
		spec.ok(out.returncode == 0 and spec.contains(out.stdout, `deleted {one}`), spec.show(out))
		spec.eq(node:get(`/api/apps/{one}/grants`).status, 404)
		spec.ne(node:cli({ "apps", "rm", one }).returncode, 0)
		spec.eq(node:mcp("delete_app", { app = two }).deleted, true)
		spec.eq(node:get(`/api/apps/{two}/grants`).status, 404)
	end)
end
