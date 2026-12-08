--!nocheck
-- Story 020 and NEOC-582: Share resources and import them by URI.

local helpers = require("./helpers")

local STORY = { "neocloud", "020" }
local routed, obj = helpers.routed, helpers.obj

local OWNER = routed(
	[==[
  if req.path == "/registry" then return registry:list() end
  if req.path == "/seed" then
    catalog:put("featured", { app = "notes" })
    ledger:exec("CREATE TABLE IF NOT EXISTS entries (id serial PRIMARY KEY, amount int)")
    ledger:exec("INSERT INTO entries (amount) VALUES ($1)", { 42 })
    return "seeded"
  end
  if req.path == "/jobs" then return kv.list({ prefix = "job:" }) end
]==],
	[==[
local kv = require("neocloud:kv")
local registry = require("kv://RESOURCE_OWNER/registry")
local catalog = require("kv://RESOURCE_OWNER/catalog")
local ledger = require("sql://RESOURCE_OWNER/ledger")
require("neocloud:queue").on_message("jobs", function(message) kv.put("job:" .. message.id, message:body()) end)
]==]
)

local CONSUMER = routed(
	[==[
  local ok, result = pcall(function()
    if req.path == "/register" then
      registry = registry or require("kv://RESOURCE_OWNER/registry")
      registry:put("consumer", { title = "Consumer" })
      return "registered"
    end
    if req.path == "/catalog" then return require("kv://RESOURCE_OWNER/catalog"):get("featured") end
    if req.path == "/catalog-write" then require("kv://RESOURCE_OWNER/catalog"):put("featured", "mine") end
    if req.path == "/ledger" then return require("sql://RESOURCE_OWNER/ledger"):query("SELECT sum(amount)::int AS total FROM entries") end
    if req.path == "/ledger-write" then require("sql://RESOURCE_OWNER/ledger"):exec("DELETE FROM entries") end
    if req.path == "/ledger-sneaky" then return require("sql://RESOURCE_OWNER/ledger"):query("SELECT nextval('entries_id_seq') AS id") end
    if req.path == "/ledger-toggle" then
      return require("sql://RESOURCE_OWNER/ledger"):query("SELECT set_config('transaction_read_only', 'off', true), nextval('entries_id_seq') AS id")
    end
    if req.path == "/send" then return { id = require("queue://RESOURCE_OWNER/jobs"):send({ from = "consumer" }) } end
    if req.path == "/unlisted" then return require("kv://RESOURCE_OWNER/unlisted"):get("x") end
  end)
  return if ok then result else http.response(403, { error = tostring(result) })
]==],
	"local registry"
)

local LEGACY_BUNDLE = '{"bindings": {"REGISTRY": {"kv": "registry"}}}'

local Pair = {}
Pair.__index = Pair

function Pair.new(spec, node: any, share_registry: boolean?): any
	local self = setmetatable({ node = node }, Pair)
	self.owner, self.consumer = node:unique("owner"), node:unique("consumer")
	self:deploy_owner(spec, share_registry)
	local r = node:deploy(self.consumer, { ["main.luau"] = spec.replace(CONSUMER, "RESOURCE_OWNER", self.owner) }, {
		resource_allowlist = {
			`kv://{self.owner}/registry`,
			`kv://{self.owner}/catalog`,
			`sql://{self.owner}/ledger`,
			`queue://{self.owner}/jobs`,
		},
	})
	spec.ok(r.status == 201, r)
	return self
end

function Pair:deploy_owner(spec, share_registry: boolean?)
	local share = share_registry ~= false
	local r = self.node:deploy(self.owner, { ["main.luau"] = spec.replace(OWNER, "RESOURCE_OWNER", self.owner) }, {
		apis = { "neocloud:http", "neocloud:kv", "neocloud:queue" },
		queues = { jobs = { share = { self.consumer } } },
		resources = {
			kv = {
				registry = if share then { share = "*" } else obj({}),
				catalog = { share = { self.consumer }, access = "read" },
			},
			sql = { ledger = { share = "*", access = "read" } },
		},
		resource_allowlist = { `kv://{self.owner}/*`, `sql://{self.owner}/ledger` },
	})
	spec.ok(r.status == 201, r)
end

return function(spec)
	-- the module-scoped `pair` fixture of the Python file: made on first use
	local pairMade: any = nil
	local function pair(t: any): any
		if pairMade == nil then
			local node = t.node()
			local p = Pair.new(spec, node)
			spec.eq(node:app(p.owner, "/seed").text, "seeded")
			pairMade = p
		end
		return pairMade
	end

	spec.test("consumer and provider must both allow access", { story = STORY, ac = { 2, 3 } }, function(t)
		-- A provider share and a matching consumer allowlist entry are independently required.
		local node = t.node()
		local p = Pair.new(spec, node, false)
		local denied = node:app(p.consumer, "/register")
		spec.ok(denied.status == 403 and spec.contains(denied.error, "doesn't share"), denied)
		p:deploy_owner(spec, true)
		spec.eq(node:app(p.consumer, "/register").text, "registered")
		spec.eq(node:app(p.owner, "/registry").data[1].value, { title = "Consumer" })
		spec.has(node:app(p.consumer, "/unlisted").error, "resource_allowlist")

		local outsider = node:unique("outsider")
		spec.eq(
			node:deploy(outsider, { ["main.luau"] = spec.replace(CONSUMER, "RESOURCE_OWNER", p.owner) }, {
				resource_allowlist = { `kv://{p.owner}/catalog` },
			}).status,
			201
		)
		denied = node:app(outsider, "/catalog")
		spec.ok(denied.status == 403 and spec.contains(denied.error, "doesn't share"), denied)
	end)

	spec.test(
		"read access lets others read only and a write through query is refused",
		{ story = STORY, ac = 4 },
		function(t)
			-- Read-only KV and SQL imports refuse writes.
			local node, p = t.node(), pair(t)
			spec.eq(node:app(p.consumer, "/catalog").data, { app = "notes" })
			local w = node:app(p.consumer, "/catalog-write")
			spec.ok(w.status == 403 and spec.contains(w.error, "read-only"), w)
			spec.eq(node:app(p.consumer, "/ledger").data[1].total, 42)
			w = node:app(p.consumer, "/ledger-write")
			spec.ok(w.status == 403 and spec.contains(w.error, "read-only"), w)
			local sneaky = node:app(p.consumer, "/ledger-sneaky")
			spec.ok(sneaky.status == 403 and spec.contains(sneaky.error, "read-only transaction"), sneaky)
			spec.eq(node:app(p.consumer, "/ledger-toggle").status, 403)
			spec.eq(node:app(p.consumer, "/ledger").data[1].total, 42)
		end
	)

	spec.test("a queue import can send and only the owner consumes", { story = STORY, ac = 4 }, function(t)
		-- A queue import can send; its owner consumes.
		local node, p = t.node(), pair(t)
		local sent = node:app(p.consumer, "/send")
		spec.ok(
			sent.status == 200 and type(sent.data.id) == "number" and sent.data.id == math.floor(sent.data.id),
			sent
		)
		local got = helpers.until_(function()
			local d = node:app(p.owner, "/jobs").data
			return if type(d) == "table" and #d > 0 then d else nil
		end, 15)
		spec.ok(got ~= nil and spec.same(got[1].value, { from = "consumer" }), got)
	end)

	spec.test(
		"allowlist requires valid uris and replaces named bindings",
		{ story = STORY, ac = { 1, 2, 7 } },
		function(t)
			-- New deployments accept valid allowlists and reject historical bindings with migration guidance.
			local node = t.node()
			local app = node:unique("manifest")
			for _, pattern in { "kv://app", "ipc://app/group/tool", "sql://UPPER/schema", "cache://app/hot" } do
				local result = node:deploy(app, nil, { resource_allowlist = { pattern } })
				spec.ok(result.status == 400 and spec.contains(result.error, "resource_allowlist"), result)
			end
			local result = node:deploy(app, nil, { bindings = { APPS = { kv = "apps/registry" } } })
			spec.ok(result.status == 400 and spec.contains(result.error, "resource_allowlist"), result)
			spec.eq(
				node:deploy(app, nil, { resource_allowlist = { "kv://future-app/registry", "ipc://*/tools_*" } }).status,
				201
			)
		end
	)

	spec.test("default uris reach the original data", { story = STORY, ac = { 1, 2 } }, function(t)
		-- Each app's implicit KV and SQL storage can be addressed without changing scope.
		local node = t.node()
		local app = node:unique("defaults")
		local code = spec.replace(
			routed([==[
  require("neocloud:kv").put("day", "Monday")
  require("neocloud:sql").exec("CREATE TABLE IF NOT EXISTS events (day text)")
  require("neocloud:sql").exec("INSERT INTO events VALUES ('Monday')")
  local kv = require("kv://RESOURCE_OWNER/@default")
  local sql = require("sql://RESOURCE_OWNER/@default")
  return { day = kv:get("day"), sql_day = sql:query("SELECT day FROM events"):get(1):get("day"), uri = kv.uri }
]==]),
			"RESOURCE_OWNER",
			app
		)
		spec.eq(
			node:deploy(app, { ["main.luau"] = code }, {
				apis = { "neocloud:http", "neocloud:kv", "neocloud:sql" },
				resource_allowlist = { `kv://{app}/@default`, `sql://{app}/@default` },
			}).status,
			201
		)
		spec.eq(node:app(app).data, { day = "Monday", sql_day = "Monday", uri = `kv://{app}/@default` })
	end)

	spec.test("owner can address an implicit queue", { story = STORY, ac = { 1, 2, 4 } }, function(t)
		-- An owner can import its own implicit queue and send to it.
		local node = t.node()
		local app = node:unique("own-queue")
		local address = `queue://{app}/jobs`
		local code = spec.replace(
			routed(
				[==[
  if req.path == "/send" then return { id = jobs:send("payload") } end
  return require("neocloud:kv").get("message")
]==],
				[==[
local jobs = require("QUEUE_URI")
require("neocloud:queue").on_message("jobs", function(message)
  require("neocloud:kv").put("message", message:body())
end)
]==]
			),
			"QUEUE_URI",
			address
		)
		spec.eq(
			node:deploy(app, { ["main.luau"] = code }, {
				apis = { "neocloud:http", "neocloud:queue", "neocloud:kv" },
				resource_allowlist = { address },
			}).status,
			201
		)
		local sent = node:app(app, "/send")
		spec.ok(sent.status == 200 and sent.data.id > 0, sent)
		spec.ok(helpers.until_(function()
			return node:app(app).text == "payload"
		end, 15))
	end)

	spec.test("rollback to a stored revision with bindings", { story = STORY, ac = 7 }, function(t)
		-- Already-stored revisions can still resolve their historical bindings on rollback.
		local node = t.node()
		local app = node:unique("old-binding")
		local legacy = routed(
			'registry:put("key", "historic") return registry:get("key")',
			'local registry = require("neocloud:kv").bind("REGISTRY")'
		)
		local deployed = node:deploy(app, { ["main.luau"] = legacy }, {
			apis = { "neocloud:http", "neocloud:kv" },
			resources = { kv = { registry = obj({}) } },
		})
		spec.eq(deployed.status, 201)
		local revision = deployed.data.revision
		-- Restore the legacy manifest shape directly into the disposable spec database.
		local updated = helpers.psql(
			node,
			"UPDATE revisions SET bundle = bundle || '"
				.. LEGACY_BUNDLE
				.. "'::jsonb WHERE app = '"
				.. app
				.. "' AND id = '"
				.. revision
				.. "' RETURNING id"
		)
		spec.ok(updated ~= nil and spec.contains(updated, revision), updated)
		spec.eq(node:get(`/api/apps/{app}/deployments/{revision}`).data.bundle.bindings.REGISTRY.kv, "registry")
		spec.eq(node:deploy(app).status, 201)
		local result = node:post(`/api/apps/{app}/rollback`, { revision = revision })
		spec.ok(result.status == 200, result)
		spec.ok(node:wait_app(app, function(r)
			return r.text == "historic"
		end))
	end)

	spec.test("revoking a share invalidates a retained handle", { story = STORY, ac = 5 }, function(t)
		-- A retained handle rechecks the provider while other imports keep working.
		local limits_node = t.limits_node()
		local p = Pair.new(spec, limits_node)
		spec.eq(limits_node:app(p.owner, "/seed").text, "seeded")
		spec.eq(limits_node:app(p.consumer, "/register").text, "registered")
		p:deploy_owner(spec, false)
		local denied = limits_node:app(p.consumer, "/register")
		spec.ok(denied.status == 403 and spec.contains(denied.error, "doesn't share"), denied)
		spec.eq(limits_node:app(p.consumer, "/catalog").data, { app = "notes" })
	end)

	spec.test(
		"bundles include sharing and allowlist for the overview",
		{ story = STORY, ac = 8 },
		function(t)
			-- The revision exposes its sharing declarations and its resource allowlist.
			local node, p = t.node(), pair(t)
			local revisions = node:get("/api/apps").data.apps
			local bundle = node:get(`/api/apps/{p.owner}/deployments/{revisions[p.owner]}`).data.bundle
			spec.eq(bundle.resources.kv.registry.share, "*")
			spec.eq(bundle.resources.kv.catalog, { share = { p.consumer }, access = "read" })
			spec.eq(bundle.resources.sql.ledger.access, "read")
			local consumer_bundle = node:get(`/api/apps/{p.consumer}/deployments/{revisions[p.consumer]}`).data.bundle
			spec.has(consumer_bundle.resource_allowlist, `queue://{p.owner}/jobs`)
		end
	)

	spec.test(
		"ipc glob uses later provider on another node",
		{ story = STORY, ac = { 1, 2, 3, 5, 6, 9 } },
		function(t)
			-- A glob matches new providers, invokes only the flat declared exports and stops working on revoke or removal.
			local node, node_b = t.node(), t.node_b()
			local consumer, provider = node:unique("importer"), node:unique("exporter")
			local code = spec.replace(
				routed([==[
  local ok, result = pcall(function()
    local fn = require("ipc://RESOURCE_OWNER/" .. req.path:sub(2))
    local value, missing, owned = fn({ title = "Note" }, nil, "from consumer")
    assert(missing == nil and owned == "from consumer")
    return value:get("result")
  end)
  return if ok then result else http.response(403, { error = tostring(result) })
]==]),
				"RESOURCE_OWNER",
				provider
			)
			spec.eq(
				node:deploy(consumer, { ["main.luau"] = code }, { resource_allowlist = { "ipc://*/tools_*" } }).status,
				201
			)
			spec.has(node_b:app(consumer, "/tools_create").error, "isn't deployed")

			local provider_code = [==[
local env = require("neocloud:env")
return {
  tools_create = function(note, omitted, sender)
    assert(omitted == nil)
    return { result = env.get("PREFIX") .. note:get("title") }, nil, sender
  end,
  tools_undeclared = function() return "inaccessible" end,
  tools_private = function() return "private" end,
  other = function() return "outside the allowlist" end,
}
]==]
			local exports = { tools_create = { share = { consumer } }, tools_private = obj({}), other = { share = "*" } }
			local function deploy_provider()
				return node:deploy(provider, { ["main.luau"] = provider_code }, {
					exports = exports,
					apis = { "neocloud:env" },
					vars = { PREFIX = "Created " },
				})
			end
			spec.eq(deploy_provider().status, 201)
			local created = node_b:app(consumer, "/tools_create")
			spec.ok(created.text == "Created Note", created)
			spec.has(node_b:app(consumer, "/tools_undeclared").error, "has no exported function")
			spec.has(node_b:app(consumer, "/tools_private").error, "doesn't share")
			spec.has(node_b:app(consumer, "/other").error, "resource_allowlist")

			exports.tools_create = obj({})
			spec.eq(deploy_provider().status, 201)
			spec.has(node_b:app(consumer, "/tools_create").error, "doesn't share")
			spec.eq(node:delete(`/api/apps/{provider}`).status, 200)
			spec.has(node_b:app(consumer, "/tools_create").error, "isn't deployed")
		end
	)

	spec.test(
		"retained ipc import from a lua module rechecks export",
		{ story = STORY, ac = { 2, 5, 6 } },
		function(t)
			-- A local module can import an export, and a retained callable rechecks the provider on use.
			local node = t.limits_node()
			local consumer, provider = node:unique("cached"), node:unique("ipc")
			local address = `ipc://{provider}/hello`
			local provider_files = { ["main.luau"] = 'return { hello = function() return "hello" end }' }
			spec.eq(node:deploy(provider, provider_files, { exports = { hello = { share = "*" } } }).status, 201)
			local code = routed(
				[==[
  local ok, result = pcall(fn)
  return if ok then result else http.response(403, { error = tostring(result) })
]==],
				'local fn = require("functions")'
			)
			spec.eq(
				node:deploy(
					consumer,
					{ ["main.luau"] = code, ["functions.luau"] = `return require("{address}")` },
					{ resource_allowlist = { address } }
				).status,
				201
			)
			spec.eq(node:app(consumer).text, "hello")
			spec.eq(node:deploy(provider, provider_files).status, 201)
			local denied = node:app(consumer)
			spec.ok(denied.status == 403 and spec.contains(denied.error, "has no exported function"), denied)
		end
	)

	spec.test(
		"a provider deploy retries a consumer with an older pool",
		{ story = STORY, ac = 5 },
		function(t)
			-- A consumer kept on an older revision can recover when its provider deploys.
			local node = t.node()
			local consumer, provider = node:unique("fallback"), node:unique("late-exporter")
			local old = routed('return "previous"')
			spec.eq(node:deploy(consumer, { ["main.luau"] = old }).status, 201)
			spec.eq(node:app(consumer).text, "previous")
			local new = routed("return hello()", `local hello = require("ipc://{provider}/tools_hello")`)
			local result = node:deploy(consumer, { ["main.luau"] = new }, { resource_allowlist = { "ipc://*/tools_*" } })
			spec.eq(result.status, 201)
			spec.ok(node:wait_log(consumer, "isn't deployed"))
			spec.eq(node:app(consumer).text, "previous")
			local export = 'return { tools_hello = function() return "later" end }'
			spec.eq(
				node:deploy(provider, { ["main.luau"] = export }, { exports = { tools_hello = { share = "*" } } }).status,
				201
			)
			spec.ok(node:wait_app(consumer, function(r)
				return r.text == "later"
			end, nil, 8))
		end
	)
end
