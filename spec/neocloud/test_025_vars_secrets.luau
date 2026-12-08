--!nocheck
-- Story 025: Set variables and secrets.

local helpers = require("./helpers")
local target = require("../harness/target")
local proc = require("../harness/proc")

local STORY = { "neocloud", "025" }
local APIS = { "neocloud:http", "neocloud:env", "@neoc/json" }
local CODE = helpers.routed(
	[==[
  local v = env.get(req.path:sub(2))
  if v == nil then return http.response(404, "unset") end
  return v]==],
	'local env = require("neocloud:env")'
)

return function(spec)
	spec.test("env get returns a variable then a secret of that name", { story = STORY, ac = 1 }, function(t)
		-- `neocloud:env` `get` returns a variable, then a secret of that name (a secret wins a name clash).
		local node = t.node()
		local app = node:unique("env")
		spec.eq(
			node:deploy(app, { ["main.luau"] = CODE }, { apis = APIS, vars = { GREETING = "hello", BOTH = "from-var" } }).status,
			201
		)
		spec.eq(node:app(app, "/GREETING").text, "hello")
		spec.eq(node:app(app, "/MISSING").status, 404)
		local put = node:put(`/api/apps/{app}/secrets/KEY`, { value = "s3cret" }).status
		spec.ok(put == 200 or put == 204, put)
		spec.ok(node:wait_app(app, function(r)
			return r.text == "s3cret"
		end, "/KEY"))
		node:put(`/api/apps/{app}/secrets/BOTH`, { value = "from-secret" })
		spec.ok(
			node:wait_app(app, function(r)
				return r.text == "from-secret"
			end, "/BOTH"),
			"a secret wins a name clash"
		)
	end)

	spec.test("a secret can be set and deleted but never read back", { story = STORY, ac = 2 }, function(t)
		-- A secret's value can be set and deleted but never read back through the console, API, CLI or MCP.
		local node = t.node()
		local app = node:unique("secret")
		node:deploy(app, { ["main.luau"] = CODE }, { apis = APIS })
		local value = "very-secret-value-4711"
		local put = node:put(`/api/apps/{app}/secrets/TOKEN`, { value = value }).status
		spec.ok(put == 200 or put == 204, put)
		local listed = node:get(`/api/apps/{app}/secrets`)
		spec.ok(spec.same(listed.data, { secrets = { "TOKEN" } }) and not spec.contains(listed.text, value), listed)
		local back = node:get(`/api/apps/{app}/secrets/TOKEN`).status
		spec.ok(back == 404 or back == 405, back)
		spec.eq(node:mcp("list_secrets", { app = app }), { "TOKEN" })
		spec.hasnt(node:cli({ "secret", "list", app }).stdout, value)
		for _, r in { node:get("/api/projects"), node:get(`/api/apps/{app}/deployments`), node:get(`/api/apps/{app}/grants`) } do
			spec.hasnt(r.text, value)
		end
		local del = node:delete(`/api/apps/{app}/secrets/TOKEN`).status
		spec.ok(del == 200 or del == 204, del)
		spec.eq(node:get(`/api/apps/{app}/secrets`).data, { secrets = {} })
		spec.ok(node:mcp("delete_secret", { app = app, name = "NOPE" }) ~= nil)
	end)

	spec.test("secrets are stored encrypted with the cluster key", { story = STORY, ac = 3 }, function(t)
		-- Secrets are stored encrypted with the cluster key.
		local n = t.fresh_node("spec-keyed2", { args = { "--cluster-key", "spec-cluster-key-abcdefghij" } })
		spec.eq(n:get("/api/platform").data.security.secrets_encrypted, true)
		n:deploy("sealed", { ["main.luau"] = CODE }, { apis = APIS })
		n:put("/api/apps/sealed/secrets/K", { value = "plain-text-value" })
		local stored = helpers.psql(n, "select value from secrets where app = 'sealed'")
		if stored == nil then
			t:skip("no psql from the embedded server's binaries to read the stored value")
		end
		spec.ok(stored ~= "" and not spec.contains(stored, "plain-text-value") and spec.startswith(stored, "v1:"), stored)
		spec.ok(
			n:wait_app("sealed", function(r)
				return r.text == "plain-text-value"
			end, "/K"),
			"and it still decrypts for the app"
		)
	end)

	spec.test("a single node with no cluster key makes one and encrypts", { story = STORY, ac = 3 }, function(t)
		-- Secrets are stored encrypted (a single node with no cluster key makes one on its first start and keeps it
		-- beside its data, so the secrets stay readable after a restart).
		if target.isDocker() then
			t:skip("docker target: the stack's nodes share a Postgres, so they are a cluster and must be given a key")
		end
		local n = t.fresh_node("spec-autokey")
		spec.eq(n:get("/api/platform").data.security.secrets_encrypted, true)
		n:deploy("sealed", { ["main.luau"] = CODE }, { apis = APIS })
		n:put("/api/apps/sealed/secrets/K", { value = "plain-text-value" })
		local stored = helpers.psql(n, "select value from secrets where app = 'sealed'")
		spec.ok(stored == nil or (spec.startswith(stored, "v1:") and not spec.contains(stored, "plain-text-value")), stored)
		spec.ok(proc.isFile(n.data_dir .. "/cluster.key"))
		n:restart()
		spec.ok(
			n:wait_app("sealed", function(r)
				return r.text == "plain-text-value"
			end, "/K", 30),
			"the secret is unreadable after a restart"
		)
	end)

	spec.test("a cluster node with no key says so loudly", { story = STORY, ac = 3 }, function(t)
		-- ...a cluster node (a shared database) given no cluster key stores plain text and warns loudly at start (every node
		-- must be given the same key).
		if not target.isDocker() then
			t:skip("a cluster needs a Postgres server of its own: the embedded one is a single node's, and keyed")
		end
		local n = t.fresh_node("spec-nokey")
		spec.eq(n:get("/api/platform").data.security.secrets_encrypted, false)
		spec.ok(
			helpers.until_(function()
				return spec.contains(n:log(), "NO CLUSTER KEY")
			end, 10),
			string.sub(n:log(), -400)
		)
	end)

	spec.test("the cli takes the value from an argument or standard input", { story = STORY, ac = 4 }, function(t)
		-- `neocloud secret set` takes the value from an argument or from standard input.
		local node = t.node()
		local app = node:unique("cli")
		node:deploy(app, { ["main.luau"] = CODE }, { apis = APIS })
		spec.eq(node:cli({ "secret", "set", app, "FROM_ARG", "arg-value" }).returncode, 0)
		spec.eq(node:cli({ "secret", "set", app, "FROM_STDIN" }, { input = "stdin-value\n" }).returncode, 0)
		spec.ok(node:wait_app(app, function(r)
			return r.text == "arg-value"
		end, "/FROM_ARG"))
		spec.ok(node:wait_app(app, function(r)
			return spec.trim(r.text) == "stdin-value"
		end, "/FROM_STDIN"))
		spec.eq(spec.words(node:cli({ "secret", "list", app }).stdout), { "FROM_ARG", "FROM_STDIN" })
		spec.eq(node:cli({ "secret", "delete", app, "FROM_ARG" }).returncode, 0)
		spec.eq(node:get(`/api/apps/{app}/secrets`).data, { secrets = { "FROM_STDIN" } })
	end)

	spec.test(
		"setting or deleting a secret applies on every node without a new revision",
		{ story = STORY, ac = 5 },
		function(t)
			-- Setting or deleting a secret applies on every node without a new revision.
			local node, node_b = t.node(), t.node_b()
			local app = node:unique("every")
			node:deploy(app, { ["main.luau"] = CODE }, { apis = APIS })
			local rev = node:get("/api/apps").data.apps[app]
			for _, n in { node, node_b } do
				spec.eq(n:app(app, "/ROTATE").status, 404)
			end
			node:put(`/api/apps/{app}/secrets/ROTATE`, { value = "one" })
			for _, n in { node, node_b } do
				spec.ok(
					helpers.until_(function()
						return n:app(app, "/ROTATE").text == "one"
					end, 5, 0.1),
					n.name
				)
			end
			node:delete(`/api/apps/{app}/secrets/ROTATE`)
			for _, n in { node, node_b } do
				spec.ok(
					helpers.until_(function()
						return n:app(app, "/ROTATE").status == 404
					end, 5, 0.1),
					n.name
				)
			end
			spec.eq(node:get("/api/apps").data.apps[app], rev)
			spec.eq(#node:get(`/api/apps/{app}/deployments`).data.revisions, 1)
		end
	)
end
