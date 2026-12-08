--!nocheck
-- Story 023: Run background work from a queue.

local helpers = require("./helpers")
local proc = require("../harness/proc")

local STORY = { "neocloud", "023" }
local routed = helpers.routed
local APIS = { "neocloud:http", "neocloud:kv", "neocloud:queue", "neocloud:sql" }

local CODE = routed(
	[==[
  if req.path == "/attempts" then return kv.list({ prefix = "try:" }) end
  if req.path == "/handled" then return sql.query("SELECT body, extract(epoch FROM at)::float8 AS at FROM handled ORDER BY id") end]==],
	[==[
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local queue = require("neocloud:queue")
sql.exec("CREATE TABLE IF NOT EXISTS handled (id serial PRIMARY KEY, body text, at timestamptz DEFAULT now())")
queue.on_message("work", function(m)
  sql.exec("INSERT INTO handled (body) VALUES ($1)", { m:body():get("task") })
end)
queue.on_message("fails", function(m)
  kv.put("try:" .. m:body():get("task") .. ":" .. m.attempts, 1)
  error("cannot process " .. m:body():get("task"))
end)
queue.on_message("flaky", function(m)
  kv.put("try:" .. m:body():get("task") .. ":" .. m.attempts, 1)
  if m.attempts == 1 then error("first delivery fails") end
  sql.exec("INSERT INTO handled (body) VALUES ($1)", { m:body():get("task") })
end)]==]
)

-- the module-scoped `app` fixture of the Python file: deployed once, on first use
local appName: string? = nil
local function app(t: any): string
	if appName == nil then
		local node = t.node()
		local name = node:unique("queue")
		local r = node:deploy(name, { ["main.luau"] = CODE }, {
			apis = APIS,
			queues = { work = helpers.obj({}), fails = { max_retries = 2 }, flaky = helpers.obj({}) },
		})
		assert(r.status == 201, tostring(r))
		node:app(name)
		appName = name
	end
	return appName :: string
end

local function send(spec, node: any, appname: string, queue: string, task: string, extra: any?): any
	local body: { [string]: any } = { body = { task = task } }
	for k, v in extra or {} do
		body[k] = v
	end
	local r = node:post(`/api/apps/{appname}/queues/{queue}/messages`, body)
	spec.ok(r.status == 202, r)
	return r.data.id
end

local function handled(node: any, appname: string): { [string]: any }
	local out = {}
	for _, h in node:app(appname, "/handled").data do
		out[h.body] = h.at
	end
	return out
end

local function deadLetters(node: any, appname: string): { any }
	return node:get(`/api/apps/{appname}/queues`).data.dead_letters
end

return function(spec)
	spec.test("a message sent with a delay is handled no earlier than the delay", { story = STORY, ac = 1 }, function(t)
		-- A message sent with a delay is handled no earlier than the delay.
		local node = t.node()
		local name = app(t)
		node:app(name, "/handled")
		local began = proc.clock()
		send(spec, node, name, "work", "later", { delay = 4 })
		send(spec, node, name, "work", "now")
		spec.ok(helpers.until_(function()
			return handled(node, name)["now"] ~= nil
		end, 15))
		spec.ok(handled(node, name)["later"] == nil, "the delayed message ran early")
		spec.ok(helpers.until_(function()
			return handled(node, name)["later"] ~= nil
		end, 20))
		spec.ok(proc.clock() - began >= 3.8)
		local far = node:post(`/api/apps/{name}/queues/work/messages`, { body = { task = "far-future" }, delay = 90000 })
		spec.ok(far.status == 400 and spec.contains(far.error, "one day"), far) -- a delay over a day is refused, not clamped
	end)

	spec.test(
		"a handler that raises is retried up to max retries then dead lettered",
		{ story = STORY, ac = 2 },
		function(t)
			-- A handler that raises is retried up to `max_retries` and the message then goes to dead letters.
			local node = t.node()
			local name = app(t)
			send(spec, node, name, "fails", "doomed")
			local got = helpers.until_(function()
				local found = {}
				for _, d in deadLetters(node, name) do
					if spec.same(d.body, { task = "doomed" }) then
						table.insert(found, d)
					end
				end
				return if #found > 0 then found else nil
			end, 40, 0.5)
			spec.ok(got ~= nil, "never dead-lettered")
			local tries = {}
			for _, e in node:get(`/api/apps/{name}/kv`, { params = { prefix = "try:doomed" } }).data.entries do
				table.insert(tries, e.key)
			end
			table.sort(tries)
			-- max_retries 2: delivered 3 times, counted from 1
			spec.eq(tries, { "try:doomed:1", "try:doomed:2", "try:doomed:3" }, tries)
			spec.has(got[1].reason, "cannot process doomed")
		end
	)

	spec.test("delivery is at least once", { story = STORY, ac = 3 }, function(t)
		-- Delivery is at least once (a message whose handler fails is delivered again until it is handled).
		local node = t.node()
		local name = app(t)
		send(spec, node, name, "flaky", "twice")
		spec.ok(helpers.until_(function()
			return handled(node, name)["twice"] ~= nil
		end, 30, 0.5))
		local tries = {}
		for _, e in node:get(`/api/apps/{name}/kv`, { params = { prefix = "try:twice" } }).data.entries do
			tries[e.key] = true
		end
		spec.ok(tries["try:twice:1"] and tries["try:twice:2"], tries)
	end)

	spec.test(
		"dead letters can be listed and redriven from the api and mcp",
		{ story = STORY, ac = 4 },
		function(t)
			-- Dead letters can be listed and redriven from the console, API and MCP.
			local node = t.node()
			local name = app(t)
			for _, q in { "nohandler-a", "nohandler-b" } do
				send(spec, node, name, q, q)
			end
			spec.ok(helpers.until_(function()
				return #deadLetters(node, name) >= 2
			end, 15))
			local listed = node:mcp("queue_status", { app = name })
			spec.ok(#listed.dead_letters > 0 and node:get(`/api/apps/{name}/queues`).data.adapter == "postgres")
			local n = node:post(`/api/apps/{name}/dead-letters/redrive`)
			spec.ok(n.status == 200 and n.data.redriven >= 2, n)
			-- redriven messages fail again at once (no consumer) and are dead letters once more, so MCP can redrive them too
			spec.ok(helpers.until_(function()
				local d = node:mcp("queue_status", { app = name }).dead_letters
				return if #d > 0 then d else nil
			end, 15))
			spec.ok(node:mcp("redrive_dead_letters", { app = name }).redriven >= 1)
		end
	)

	spec.test(
		"a message for a queue with no handler goes to dead letters at once",
		{ story = STORY, ac = 5 },
		function(t)
			-- A message for a queue the app has no handler for ... goes to dead letters at once.
			local node = t.node()
			local name = app(t)
			send(spec, node, name, "ghost-queue", "ghost")
			local got = helpers.until_(function()
				local found = {}
				for _, d in deadLetters(node, name) do
					if d.queue == "ghost-queue" then
						table.insert(found, d)
					end
				end
				return if #found > 0 then found else nil
			end, 10)
			spec.ok(got ~= nil and got[1].reason == "no consumer for this queue" and got[1].attempts == 1, got)
		end
	)

	spec.test(
		"a message for an app with no live revision goes to dead letters at once",
		{ story = STORY, ac = 5 },
		function(t)
			-- ...or for an app with no live revision, goes to dead letters at once (a catalog app still waiting for its first
			-- release to be accepted has no live revision).
			local source_node, hosts = t.source_node(), t.hosts()
			hosts:publish("v1.0.0", { ["draft-1.0.0.tar.gz"] = helpers.app_archive("v1.0.0") })
			local name = source_node:unique("draftq")
			local r = source_node:put(`/api/apps/{name}/source`, {
				kind = "github",
				url = hosts.gh_origin,
				token = helpers.FakeHosts.GH_TOKEN,
				location = "acme/apps",
				asset = "draft-*",
			})
			spec.ok(r.status == 200 and r.data.live == nil, r)
			local sent = source_node:post(`/api/apps/{name}/queues/q/messages`, { body = { a = 1 } })
			spec.ok(sent.status == 202, sent)
			local got = helpers.until_(function()
				local d = deadLetters(source_node, name)
				return if #d > 0 then d else nil
			end, 10)
			spec.ok(got ~= nil, "no dead letter for an app with no live revision")
		end
	)
end
