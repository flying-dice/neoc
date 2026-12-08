--!nocheck
-- Stories 026 and 027: the cache port and its Valkey adapter, queues and their Kafka adapter.
--
-- Valkey and Kafka are separate services: set NEOCLOUD_SPEC_VALKEY_URL / NEOCLOUD_SPEC_KAFKA_BROKERS to run the tests that
-- need them (crates/neocloud/benchmarks/features/with-api-adapters.sh starts both and sets them, as CI does); otherwise
-- they skip.

local helpers = require("./helpers")
local proc = require("../harness/proc")
local json = require("@std/json")

local routed = helpers.routed

local function setting(name: string): string?
	local v = proc.getenv(name)
	return if v ~= nil and v ~= "" then v else nil
end

local VALKEY = setting("NEOCLOUD_SPEC_VALKEY_URL")
local KAFKA = setting("NEOCLOUD_SPEC_KAFKA_BROKERS")
local FIXTURES = `{proc.spec}/neocloud/fixtures`
local GOLDEN = `{FIXTURES}/conformance.golden.json`

local NEEDS_VALKEY =
	"needs a Valkey service: set NEOCLOUD_SPEC_VALKEY_URL (crates/neocloud/benchmarks/features/with-api-adapters.sh)"
local NEEDS_KAFKA =
	"needs a Kafka-compatible broker: set NEOCLOUD_SPEC_KAFKA_BROKERS (crates/neocloud/benchmarks/features/with-api-adapters.sh)"

--- Deploy the conformance app through the CLI and run it; returns expected, result, diffs.
local function conformance(spec, t: any, node: any): (any, any, any)
	local app = "conformance"
	local dest = `{t:tmp()}/{app}` -- under the temp root, which a docker-target CLI can see
	proc.copy(`{FIXTURES}/{app}`, dest)
	spec.eq(node:cli({ "deploy", dest, "--grant-declared" }).returncode, 0)
	node:wait_app(app, function(r)
		return r.status == 200
	end, "/?run=warm")
	local result = node:app(app, `/?run=c{math.floor(os.time() * 1000)}`).data
	local expected = helpers.plain(json.deserialize(proc.read(GOLDEN)))
	local diffs = {}
	for i = 1, math.min(#expected, #result) do
		local e, r = expected[i], result[i]
		if not spec.same(e[2], r[2]) then
			table.insert(diffs, { e[1], e[2], r[2] })
		end
	end
	return expected, result, diffs
end

return function(spec)
	spec.test("the cache works on postgres by default", { story = { "neocloud", "026" }, ac = 1 }, function(t)
		-- The cache works on Postgres by default (and on Valkey when a Valkey URL is configured, with the same results).
		local node = t.node()
		local cache = node:get("/api/platform").data.adapters.cache
		spec.eq(cache, "postgres")
		local app = node:unique("cache")
		local code = routed(
			[==[
      cache.set("greeting", "hello", { ex = 60 })
      local n = cache.incr("counter")
      return { greeting = cache.get("greeting"), counter = n }]==],
			'local cache = require("neocloud:cache")'
		)
		spec.eq(node:deploy(app, { ["main.luau"] = code }, { apis = { "neocloud:http", "neocloud:cache" } }).status, 201)
		local first = node:app(app).data
		spec.ok(first.greeting == "hello" and node:app(app).data.counter == first.counter + 1, first)
	end)

	spec.test("the conformance suite passes on postgres", { story = { "neocloud", "026" }, ac = 2 }, function(t)
		-- A conformance suite passes against both (here against the Postgres cache: every recorded command matches).
		local expected, result, diffs = conformance(spec, t, t.node())
		spec.ok(#result == #expected and #expected >= 40, `{#result} {#expected}`)
		spec.eq(diffs, {}, diffs)
	end)

	spec.test("the cache works on valkey with the same results", {
		story = { "neocloud", "026" },
		ac = 1,
		skip = if VALKEY then nil else NEEDS_VALKEY,
	}, function(t)
		-- ...and on Valkey when a Valkey URL is configured, with the same results.
		local n = helpers.Node.new(t.neocloud_bin(), t.scratch(), "spec-valkey", { args = { "--valkey-url", VALKEY } })
		t:cleanup(function()
			n:stop()
		end)
		n:start()
		spec.eq(n:get("/api/platform").data.adapters.cache, "valkey")
		local _, _, diffs = conformance(spec, t, n)
		spec.eq(diffs, {}, diffs)
	end)

	spec.test("platform and mcp report the active cache adapter", { story = { "neocloud", "026" }, ac = 3 }, function(t)
		-- `GET /api/platform` and MCP `platform_info` report which adapter is active.
		local node = t.node()
		spec.eq(node:get("/api/platform").data.adapters.cache, "postgres")
		spec.eq(node:mcp("platform_info").adapters.cache, "postgres")
	end)

	spec.test("switching the cache starts it empty", {
		story = { "neocloud", "026" },
		ac = 4,
		skip = if VALKEY then nil else NEEDS_VALKEY,
	}, function(t)
		-- Switching the cache starts it empty: nothing is copied between the two.
		local code = routed(
			'if req.path == "/set" then require("neocloud:cache").set("k", "v") return "ok" end\n'
				.. 'return tostring(require("neocloud:cache").get("k"))',
			""
		)
		local n = helpers.Node.new(t.neocloud_bin(), t.scratch(), "spec-switch")
		t:cleanup(function()
			n:stop()
		end)
		n:start()
		n:deploy("sw", { ["main.luau"] = code }, { apis = { "neocloud:http", "neocloud:cache" } })
		n:app("sw", "/set")
		spec.eq(n:app("sw", "/get").text, "v")
		n:stop()
		n.extra_args = { "--valkey-url", VALKEY }
		n:start()
		local r = n:wait_app("sw", function(x)
			return x.status == 200
		end, "/get")
		spec.ok(r ~= nil and r.text == "nil", r)
	end)

	spec.test("queue sends and handlers work on kafka with delays and dead letters", {
		story = { "neocloud", "027" },
		ac = 1,
		skip = if KAFKA then nil else NEEDS_KAFKA,
	}, function(t)
		-- With a broker list configured, queue sends and handlers work as before with delays and dead letters.
		local n = helpers.Node.new(t.neocloud_bin(), t.scratch(), "spec-kafka", { args = { "--kafka-brokers", KAFKA } })
		t:cleanup(function()
			n:stop()
		end)
		n:start()
		spec.eq(n:get("/api/platform").data.adapters.queue, "kafka")
		local code = routed(
			'return require("neocloud:kv").list({ prefix = "job:" })',
			[==[
local kv = require("neocloud:kv")
require("neocloud:queue").on_message("jobs", function(m) if m:body():get("task") == "fail" then error("no") end kv.put("job:" .. m:body():get("task"), 1) end)]==]
		)
		n:deploy("kq", { ["main.luau"] = code }, {
			apis = { "neocloud:http", "neocloud:kv", "neocloud:queue" },
			queues = { jobs = { max_retries = 1 } },
		})
		n:post("/api/apps/kq/queues/jobs/messages", { body = { task = "ok" } })
		n:post("/api/apps/kq/queues/jobs/messages", { body = { task = "fail" } })
		spec.ok(helpers.until_(function()
			local d = n:app("kq").data
			return if type(d) == "table" and #d > 0 then d else nil
		end, 30))
		spec.ok(helpers.until_(function()
			local d = n:get("/api/apps/kq/queues").data.dead_letters
			return if #d > 0 then d else nil
		end, 40))
	end)

	spec.test("switching to kafka does not move queued messages", {
		story = { "neocloud", "027" },
		ac = 3,
		skip = if KAFKA then nil else NEEDS_KAFKA,
	}, function(t)
		-- Switching to Kafka does not move queued messages: messages still waiting in Postgres are not delivered while Kafka
		-- is configured.
		local node = helpers.Node.new(t.neocloud_bin(), t.scratch(), "spec-kafka-switch")
		t:cleanup(function()
			node:dispose()
		end)
		node:start()
		local app = node:unique("queue-switch")
		local path = `/api/apps/{app}/queues/jobs/messages`
		local delay = 10
		local code = routed(
			"return tostring(kv.get(req.path))",
			[==[
local kv = require("neocloud:kv")
require("neocloud:queue").on_message("jobs", function(message)
    kv.put("/" .. message:body():get("task"), "delivered")
end)]==]
		)
		spec.eq(
			node:deploy(app, { ["main.luau"] = code }, {
				apis = { "neocloud:http", "neocloud:kv", "neocloud:queue" },
				queues = { jobs = helpers.obj({}) },
			}).status,
			201
		)
		spec.eq(node:post(path, { body = { task = "old" }, delay = delay }).status, 202)
		local due = proc.clock() + delay
		node:stop()

		node.extra_args = { "--kafka-brokers", KAFKA }
		node:start()
		spec.eq(node:get("/api/platform").data.adapters.queue, "kafka")
		spec.eq(node:post(path, { body = { task = "new" } }).status, 202)
		spec.ok(helpers.until_(function()
			return node:app(app, "/new").text == "delivered"
		end, 30))
		proc.sleep(math.max(0, due + 1 - proc.clock()))
		spec.eq(node:app(app, "/old").text, "nil")
		node:stop()

		node.extra_args = {}
		node:start()
		spec.eq(node:get("/api/platform").data.adapters.queue, "postgres")
		spec.ok(helpers.until_(function()
			return node:app(app, "/old").text == "delivered"
		end, 15))
	end)
end
