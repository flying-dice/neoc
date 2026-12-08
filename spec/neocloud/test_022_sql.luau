--!nocheck
-- Story 022: Use my own SQL database.

local helpers = require("./helpers")
local proc = require("../harness/proc")

local STORY = { "neocloud", "022" }
local SQLAPP = helpers.routed(
	[==[
  if req.path == "/setup" then
    sql.exec("CREATE TABLE IF NOT EXISTS notes (id serial PRIMARY KEY, text text NOT NULL)")
    return "ok"
  end
  if req.path == "/insert" then return sql.query("INSERT INTO notes (text) VALUES ($1) RETURNING id, text", { "hello" }) end
  if req.path == "/batch" then
    local ok = pcall(sql.batch, { { sql = "INSERT INTO notes (text) VALUES ($1)", params = { "in a batch" } },
                                  { sql = "INSERT INTO notes (text) VALUES (NULL)" } })
    local out = json.object()
    out:set("failed", not ok)
    out:set("count", sql.query("SELECT count(*)::int AS n FROM notes"):get(1):get("n"))
    return out
  end
  if req.path == "/batch-ok" then
    sql.batch({ { sql = "INSERT INTO notes (text) VALUES ('a')" }, { sql = "INSERT INTO notes (text) VALUES ('b')" } })
    return "ok"
  end
  if req.path == "/rows" then return sql.query("SELECT id, text FROM notes ORDER BY id") end
  if req.path == "/doc" then
    return sql.query("SELECT json_build_object('count', count(*), 'texts', json_agg(text ORDER BY id)) AS doc FROM notes"):get(1):get("doc")
  end
  if req.path == "/who" then return sql.batch({ { sql = "RESET ROLE" }, { sql = "SELECT current_user::text AS who, session_user::text AS session", rows = true } }) end
  if req.path == "/attacks" then
    local out = {}
    for _, attack in ipairs(attacks) do
      local ok_exec = pcall(function() sql.exec(attack) end)
      local ok_batch = pcall(function() sql.batch({ { sql = "RESET ROLE" }, { sql = attack } }) end)
      local ok_query = pcall(function() return sql.query(attack) end)
      table.insert(out, { sql = attack, exec = ok_exec, batch = ok_batch, query = ok_query })
    end
    return out
  end
  if req.path == "/me" then return sql.query("SELECT current_user::text AS who") end]==],
	[==[
local sql = require("neocloud:sql")
local json = require("@neoc/json")
local attacks = {
  "SET ROLE postgres", "SET SESSION AUTHORIZATION postgres",
  "SELECT * FROM public.secrets", "SELECT * FROM public.apps", "CREATE TABLE public.leak (v text)",
  "SELECT * FROM pg_authid", "CREATE ROLE intruder LOGIN", "DROP SCHEMA public CASCADE", "ALTER ROLE postgres PASSWORD 'x'",
}]==]
)
local APIS = { "neocloud:http", "neocloud:sql", "@neoc/json" }

-- the module-scoped `app` fixture of the Python file: deployed once, on first use
local appName: string? = nil
local function app(t: any): string
	if appName == nil then
		local node = t.node()
		local name = node:unique("sql")
		assert(node:deploy(name, { ["main.luau"] = SQLAPP }, { apis = APIS }).status == 201)
		assert(node:app(name, "/setup").text == "ok")
		appName = name
	end
	return appName :: string
end

return function(spec)
	spec.test(
		"query exec and batch run in the apps own schema and a batch is one transaction",
		{ story = STORY, ac = 1 },
		function(t)
			-- `query`, `exec` and `batch` (one transaction) run against the app's own schema.
			local node, name = t.node(), app(t)
			spec.eq(node:app(name, "/insert").data[1].text, "hello")
			local b = node:app(name, "/batch").data
			spec.ok(b.failed == true and b.count == 1, "the failing batch rolled back whole")
			spec.eq(node:app(name, "/batch-ok").text, "ok")
			spec.eq(#node:app(name, "/rows").data, 3)
		end
	)

	spec.test("the apps login cannot escape", { story = STORY, ac = 2 }, function(t)
		-- The app's login cannot read or write the platform's tables, another app's schema or any role; a statement trying
		-- to is refused.
		local node, name = t.node(), app(t)
		local who = node:app(name, "/who").data
		local whoText = spec.show(who)
		spec.ok(spec.contains(whoText, "nc_app_") and not spec.contains(whoText, "postgres"), who)
		local attacks = node:app(name, "/attacks").data
		spec.eq(#attacks, 9)
		local leaked = {}
		for _, a in attacks do
			if a.exec or a.batch or a.query then
				table.insert(leaked, a)
			end
		end
		spec.eq(leaked, {}, leaked)
		spec.ok(#node:app(name, "/rows").data >= 3, "its own data is untouched")
		local other = node:unique("sqlother")
		node:deploy(other, { ["main.luau"] = SQLAPP }, { apis = APIS })
		node:app(other, "/setup")
		local otherRole = string.gsub(node:app(other, "/me").data[1].who, "nc_app_", "nc_app_")
		local schema_attack = node:post(`/api/apps/{name}/sql`, { sql = `SELECT * FROM {otherRole}.notes` })
		spec.eq(schema_attack.status, 400)
		local guess = node:post(`/api/apps/{name}/sql`, { sql = `SELECT * FROM "{other}".notes` })
		spec.eq(guess.status, 400, "another app's schema is refused")
	end)

	spec.test(
		"rows come back as one handle and postgres can build the whole document",
		{ story = STORY, ac = 3 },
		function(t)
			-- Rows come back as one handle; Postgres can build the whole response document.
			local node, name = t.node(), app(t)
			local rows = node:app(name, "/rows")
			spec.ok(spec.startswith(rows.headers["content-type"], "application/json") and rows.data[1].text == "hello", rows)
			local doc = node:app(name, "/doc").data
			spec.ok(doc.count == #doc.texts and doc.texts[1] == "hello", doc)
		end
	)

	spec.test("the console runner and the mcp sql tool run as that app", { story = STORY, ac = 4 }, function(t)
		-- The SQL runner in the console and the MCP `sql` tool run as that app.
		local node, name = t.node(), app(t)
		local me = node:app(name, "/me").data[1].who
		local api = node:post(`/api/apps/{name}/sql`, { sql = "select current_user::text as who" })
		spec.ok(api.status == 200 and api.data.rows[1].who == me, api)
		spec.eq(node:mcp("sql", { app = name, sql = "select current_user::text as who" }).rows[1].who, me)
		spec.eq(node:post(`/api/apps/{name}/sql`, { sql = "select * from public.secrets" }).status, 400)
		spec.ok(
			node:post(`/api/apps/{name}/sql`, { sql = "select count(*)::int as n from notes", rows = true }).data.rows[1].n >= 3
		)
		local failing = node:post(`/api/apps/{name}/sql`, { sql = "selec nonsense" })
		spec.ok(failing.status == 400 and failing.error ~= "", failing)
	end)

	spec.test("a statement is stopped after ten seconds", { story = STORY, ac = 5 }, function(t)
		-- A statement is stopped after 10 seconds.
		local node, name = t.node(), app(t)
		local began = proc.clock()
		local r = node:post(`/api/apps/{name}/sql`, { sql = "select pg_sleep(30)" }, { timeout = 40 })
		local took = proc.clock() - began
		spec.ok(r.status == 400, r)
		spec.ok(took >= 9 and took <= 14, string.format("stopped after %.1f s", took))
	end)
end
