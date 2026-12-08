--!nocheck
-- Story 036 (and the adapter criterion of story 028): install a telemetry adapter.

local helpers = require("./helpers")
local proc = require("../harness/proc")
local json = require("@std/json")
local task = require("@lute/task")

local HTTP, node_host, routed, until_ = helpers.HTTP, helpers.node_host, helpers.routed, helpers.until_

local webhookText: string? = nil
local function webhook(): string
	if webhookText == nil then
		webhookText = proc.read(helpers.CRATE .. "/adapters/webhook.luau") -- not at module load: reading yields
	end
	return webhookText :: string
end
local PRINTER = routed('print("tick " .. req.path) return "ok"', "local _ = 0")

local function clear(list: { any })
	for i = #list, 1, -1 do
		list[i] = nil
	end
end

local function has(list: { any }, v: any): boolean
	return table.find(list, v) ~= nil
end

local function concat(a, b)
	local out = table.clone(a)
	for _, v in b do
		table.insert(out, v)
	end
	return out
end

local function last3(list: { any }): any
	local out = {}
	for i = math.max(1, #list - 2), #list do
		table.insert(out, list[i])
	end
	return out
end

-- -- the sink -------------------------------------------------------------------------------------------------------

--- A tiny HTTP server the adapters call: records bodies, redirects, answers big, answers slowly. Made on first use and
--- closed at the end of the run (the module-scoped `sink` fixture of the Python file).
local sinkValue = nil
local function sink(spec): any
	if sinkValue == nil then
		local s = { records = {}, batches = {}, paths = {} }
		local server = helpers.serve(function(req)
			local path = req.path
			if req.method == "GET" then
				table.insert(s.paths, path)
				if path == "/redirect" then
					return { status = 302, body = "", headers = { location = "/final" } }
				end
				if path == "/big" then
					return { status = 200, body = string.rep("a", 9 * 1024 * 1024), headers = {} }
				end
				if path == "/slow" then
					task.wait(3)
					return { status = 200, body = "late", headers = {} }
				end
				return { status = 200, body = "hello", headers = {} }
			end
			local body = req.body or ""
			table.insert(s.paths, path)
			if path == "/ingest" then
				local ok, parsed = pcall(json.deserialize, body)
				if ok then
					local list = helpers.plain(parsed)
					if type(list) == "table" then
						for _, b in list do
							table.insert(s.batches, b)
						end
					end
				end
			else
				table.insert(s.records, body)
			end
			return { status = 204, body = "", headers = {} }
		end)
		s.server = server
		s.port = server.port
		s.host = `{node_host()}:{server.port}`
		s.url = "http://" .. s.host
		spec.onExit(function()
			server.close()
		end)
		sinkValue = s
	end
	return sinkValue
end

--- A fresh app that prints on every request (the `app` fixture).
local function newApp(t: any): string
	local node = t.node()
	local name = node:unique("adapt")
	local r = node:deploy(name, { ["main.luau"] = PRINTER }, { apis = HTTP })
	assert(r.status == 201, tostring(r))
	return name
end

local function install(node, name, source, config, grants, kw)
	local body = { name = name, port = "telemetry", source = source, config = config or helpers.obj({}), grants = grants or {} }
	for k, v in kw or {} do
		body[k] = v
	end
	return node:post("/api/adapters", body)
end

local function remove(node, names)
	for _, n in names do
		node:delete(`/api/adapters/{n}`)
	end
end

local function adapters(node)
	local out = {}
	for _, a in node:get("/api/adapters").data.adapters do
		out[a.name] = a
	end
	return out
end

--- The `names` fixture: adapters a test made, removed when it ends.
local function names_for(t: any)
	local made = {}
	local node = t.node()
	t:cleanup(function()
		remove(node, made)
	end)
	return made
end

--- Some batch of the sink carries `needle` in its message.
local function anyBatch(s, needle: string): boolean
	for _, b in s.batches do
		if type(b) == "table" and string.find(tostring(b.message or ""), needle, 1, true) ~= nil then
			return true
		end
	end
	return false
end

--- Install a script that reports through POST /record; fire log traffic; return the first record.
local function probe(node, s, app, names, name, script, config, grants, wait)
	table.insert(names, name)
	local cfg = { url = s.url }
	for k, v in config or {} do
		cfg[k] = v
	end
	local r = install(node, name, script, cfg, if grants == nil then { s.host } else grants)
	assert(r.status == 201, tostring(r))
	clear(s.records)
	for _ = 1, 3 do
		node:app(app, "/x")
	end
	return until_(function()
		return s.records[1]
	end, wait or 20, 0.3)
end

local REPORT = [[
local adapter = require("neocloud:adapter")
local url = adapter.config():get("url")
local function report(text) pcall(adapter.request, "POST", url .. "/record", tostring(text)) end
]]

return function(spec)
	spec.test(
		"an adapter installs receives batches and installing a name again replaces it",
		{ story = { "neocloud", "036" }, ac = 1, also = { { "neocloud", "028", 3 } } },
		function(t)
			-- `POST /api/adapters` ... installs a script with a name, the port `telemetry`, a JSON config and the hosts it may
			-- reach; installing a name again replaces it. A telemetry adapter written in Luau can be installed and receives
			-- batches.
			local node, s = t.node(), sink(spec)
			local app, names = newApp(t), names_for(t)
			local name = "hook-" .. app
			table.insert(names, name)
			local r = install(node, name, webhook(), { url = s.url .. "/ingest" }, { s.host })
			spec.eq(r.status, 201, r)
			node:app(app, "/first")
			spec.ok(
				until_(function()
					return if anyBatch(s, "tick /first") then true else nil
				end, 25, 0.3),
				spec.show(last3(s.batches))
			)
			local again = install(node, name, webhook(), { url = s.url .. "/ingest", token = "t" }, { s.host })
			spec.eq(again.status, 201)
			local listed = {}
			for _, a in node:get("/api/adapters").data.adapters do
				if a.name == name then
					table.insert(listed, a)
				end
			end
			spec.ok(#listed == 1 and listed[1].config.token == "t", spec.show(listed))
		end
	)

	spec.test("mcp can install toggle and remove an adapter", { story = { "neocloud", "036" }, ac = 1 }, function(t)
		-- `POST /api/adapters`, MCP or the Adapters page installs a script (MCP offers tools to install, toggle and remove).
		local node = t.node()
		local names = names_for(t)
		local name = node:unique("mcpad")
		table.insert(names, name)
		local out = node:mcp("install_adapter", {
			name = name,
			port = "telemetry",
			source = webhook(),
			config = { url = "http://127.0.0.1:9/x" },
			grants = { "127.0.0.1:9" },
			activate = false,
		})
		spec.ok(out.name == name and out.active == false, spec.show(out))
		spec.eq(node:mcp("set_adapter_active", { name = name, active = true }).active, true)
		local found = false
		for _, a in node:mcp("list_adapters") do
			if a.name == name and a.active then
				found = true
			end
		end
		spec.ok(found)
		spec.eq(node:mcp("remove_adapter", { name = name }).removed, name)
		for _, a in node:mcp("list_adapters") do
			spec.ne(a.name, name)
		end
	end)

	for _, script in { "return 42", "return {}", "this is not luau (", 'error("fails at load")', "return { export_batch = 1 }" } do
		spec.test(`a script that does not load or export a batch function is refused and nothing is stored [{script}]`, { story = { "neocloud", "036" }, ac = 2 }, function(t)
			-- A script that does not load, or does not return an `export_batch` function, is refused at install and nothing is
			-- stored.
			local node = t.node()
			local name = node:unique("broken")
			local r = install(node, name, script)
			spec.ok(r.status == 400 and r.error ~= "", r)
			spec.ok(adapters(node)[name] == nil)
		end)
	end

	spec.test("an adapter can be deactivated activated and removed", { story = { "neocloud", "036" }, ac = 3 }, function(t)
		-- An installed adapter is active unless installed inactive; it can be deactivated, activated and removed, and every
		-- node reloads its adapters when that happens.
		local node, s = t.node(), sink(spec)
		local app, names = newApp(t), names_for(t)
		local name = "toggle-" .. app
		table.insert(names, name)
		spec.eq(install(node, name, webhook(), { url = s.url .. "/ingest" }, { s.host }).status, 201)
		spec.eq(adapters(node)[name].active, true)
		local inactive = node:unique("inactive")
		table.insert(names, inactive)
		spec.eq(install(node, inactive, webhook(), { url = s.url .. "/ingest" }, { s.host }, { activate = false }).status, 201)
		spec.eq(adapters(node)[inactive].active, false)
		spec.ok(node:post(`/api/adapters/{name}/deactivate`).status == 200 and adapters(node)[name].active == false)
		proc.sleep(2)
		clear(s.batches)
		node:app(app, "/while-off")
		proc.sleep(6)
		spec.ok(not anyBatch(s, "while-off"), "a deactivated adapter delivered")
		spec.ok(node:post(`/api/adapters/{name}/activate`).status == 200 and adapters(node)[name].active == true)
		node:app(app, "/while-on")
		spec.ok(until_(function()
			return if anyBatch(s, "while-on") then true else nil
		end, 25, 0.3))
		local st = node:delete(`/api/adapters/{name}`).status
		spec.ok((st == 200 or st == 204) and adapters(node)[name] == nil)
	end)

	spec.test("every node reloads its adapters", { story = { "neocloud", "036" }, ac = 3 }, function(t)
		-- ...every node reloads its adapters when that happens (a second node delivers log lines after an install).
		local node, node_b, s = t.node(), t.node_b(), sink(spec)
		local names = names_for(t)
		local app = node_b:unique("othernode")
		node:deploy(app, { ["main.luau"] = PRINTER }, { apis = HTTP })
		local name = "peer-" .. app
		table.insert(names, name)
		spec.eq(install(node, name, webhook(), { url = s.url .. "/ingest" }, { s.host }).status, 201)
		spec.eq(node_b:app(app, "/warm").status, 200)
		proc.sleep(2)
		node_b:app(app, "/on-node-b")
		spec.ok(until_(function()
			return if anyBatch(s, "on-node-b") then true else nil
		end, 25, 0.3), "node b never delivered")
	end)

	spec.test("an adapter reaches only its granted hosts", { story = { "neocloud", "036" }, ac = 4 }, function(t)
		-- An adapter reaches the network only through `adapter.request`, only to the hosts it was granted (`host` or
		-- `host:port`).
		local node, s = t.node(), sink(spec)
		local app, names = newApp(t), names_for(t)
		local script = REPORT
			.. [==[return { export_batch = function(batch)
  local ok, err = pcall(adapter.request, "GET", "http://localhost:]==]
			.. tostring(s.port)
			.. [==[/")
  report(ok and "reached" or ("refused: " .. tostring(err)))
  local ok2 = pcall(adapter.request, "GET", "http://example.com/")
  report(ok2 and "reached-example" or "refused-example")
end }]==]
		local first = probe(node, s, app, names, "granted-" .. app, script)
		spec.ok(first ~= nil)
		-- `localhost` is not `127.0.0.1`: judged by the answer below
		spec.ok(spec.startswith(first, "refused") or first == "reached", first)
		local seen = until_(function()
			return if has(s.records, "refused-example") then true else nil
		end, 10, 0.3)
		spec.ok(seen, spec.show(s.records))
		spec.ok(not has(s.records, "reached-example"), spec.show(s.records))
		-- a host-only grant reaches any port of that host
		table.insert(names, "hostonly-" .. app)
		spec.eq(
			install(node, "hostonly-" .. app, REPORT .. 'return { export_batch = function() report("hostonly") end }', { url = s.url }, { node_host() }).status,
			201
		)
		clear(s.records)
		node:app(app, "/y")
		spec.ok(until_(function()
			return if has(s.records, "hostonly") then true else nil
		end, 20, 0.3))
	end)

	spec.test("an adapter follows no redirects and reads at most 8 mib and has a timeout", { story = { "neocloud", "036" }, ac = 4 }, function(t)
		-- ...follows no redirects, reads at most 8 MiB of an answer and waits 10 s by default (0.1 to 60 s).
		local node, s = t.node(), sink(spec)
		local app, names = newApp(t), names_for(t)
		local script = REPORT .. [==[return { export_batch = function(batch)
  local r = adapter.request("GET", url .. "/redirect")
  report("redirect:" .. tostring(r.status))
  local ok, err = pcall(adapter.request, "GET", url .. "/big")
  report("big:" .. (ok and "ok" or "refused"))
  local ok2 = pcall(adapter.request, "GET", url .. "/slow", nil, { timeout = 0.5 })
  report("slow:" .. (ok2 and "waited" or "timed-out"))
  local ok3 = pcall(adapter.request, "GET", url .. "/", nil, { timeout = 0.01 })
  report("tiny:" .. (ok3 and "accepted" or "refused"))
  local ok4 = pcall(adapter.request, "GET", url .. "/", nil, { timeout = 61 })
  report("huge:" .. (ok4 and "accepted" or "refused"))
end }]==]
		probe(node, s, app, names, "limits-" .. app, script)
		spec.ok(
			until_(function()
				return if has(s.records, "huge:refused") or has(s.records, "huge:accepted") then true else nil
			end, 25, 0.3),
			spec.show(s.records)
		)
		spec.ok(has(s.records, "redirect:302"), spec.show(s.records))
		spec.ok(has(s.records, "big:refused"), "an answer over 8 MiB is refused")
		spec.ok(has(s.records, "slow:timed-out"), spec.show(s.records))
		spec.ok(
			(has(s.records, "tiny:refused") or has(s.records, "tiny:accepted")) and (has(s.records, "huge:refused") or has(s.records, "huge:accepted")),
			"out-of-range timeouts are clamped or refused, never hang"
		)
		spec.ok(not has(s.paths, "/final"), "a redirect was followed")
	end)

	spec.test("an adapter can require only a short fixed list of modules", { story = { "neocloud", "036" }, ac = 5 }, function(t)
		-- An adapter runs on its own sandboxed VM ... and can require only a short fixed list of modules (`@neoc/time`,
		-- `@neoc/json`, `@neoc/base64`, `@neoc/chrono`, `@neoc/compress`, `@neoc/crypto`, `@neoc/hash`, `@neoc/hex`, `@neoc/hmac`,
		-- `@neoc/random`, `@neoc/text`, `@neoc/url`, `neocloud:adapter`).
		local node, s = t.node(), sink(spec)
		local app, names = newApp(t), names_for(t)
		local allowed = {
			"@neoc/time", "@neoc/json", "@neoc/base64", "@neoc/chrono", "@neoc/compress", "@neoc/crypto", "@neoc/hash", "@neoc/hex",
			"@neoc/hmac", "@neoc/random", "@neoc/text", "@neoc/url", "neocloud:adapter",
		}
		local denied = { "neocloud:kv", "neocloud:sql", "neocloud:http", "@neoc/http", "@neoc/regex", "@neoc/csv", "@neoc/io", "@neoc/fs", "@neoc/websocket" }
		local quoted = {}
		for _, m in concat(allowed, denied) do
			table.insert(quoted, json.serialize(m))
		end
		local script = REPORT
			.. "return { export_batch = function()\n  for _, m in ipairs({"
			.. table.concat(quoted, ", ")
			.. '}) do local ok = pcall(require, m) report((ok and "yes:" or "no:") .. m) end\nend }'
		probe(node, s, app, names, "mods-" .. app, script)
		spec.ok(until_(function()
			return if has(s.records, "no:" .. denied[#denied]) then true else nil
		end, 25, 0.3), spec.show(s.records))
		for _, m in allowed do
			spec.ok(has(s.records, "yes:" .. m), m .. " " .. spec.show(s.records))
		end
		for _, m in denied do
			spec.ok(has(s.records, "no:" .. m), m .. " " .. spec.show(s.records))
		end
	end)

	spec.test("an adapter batch has a 10 second budget and a 64 mib heap", { story = { "neocloud", "036" }, ac = 5 }, function(t)
		-- ...a 10 s budget per batch and a 64 MiB heap.
		local node, s = t.node(), sink(spec)
		local app, names = newApp(t), names_for(t)
		local heap = REPORT
			.. 'return { export_batch = function() local t = {} for i = 1, 1e8 do t[i] = string.rep("x", 1024) .. i end report("heap-not-stopped") end }'
		table.insert(names, "heap-" .. app)
		spec.eq(install(node, "heap-" .. app, heap, { url = s.url }, { s.host }).status, 201)
		clear(s.records)
		node:app(app, "/z")
		proc.sleep(8)
		spec.ok(not has(s.records, "heap-not-stopped"))
		spec.ok(node:get(`/api/apps/{app}/logs`).status == 200 and node:app(app, "/after").text == "ok", "logging and apps carry on")
		remove(node, { "heap-" .. app })
		local loop = REPORT .. 'return { export_batch = function() report("loop-started") while true do end end }'
		table.insert(names, "loop-" .. app)
		spec.eq(install(node, "loop-" .. app, loop, { url = s.url }, { s.host }).status, 201)
		clear(s.records)
		node:app(app, "/z")
		spec.ok(until_(function()
			return if has(s.records, "loop-started") then true else nil
		end, 15, 0.3))
		local began = proc.clock()
		spec.ok(until_(function()
			local log = node:log()
			return if spec.contains(log, "time budget") or spec.contains(string.lower(log), "budget") then true else nil
		end, 20, 0.5), string.sub(node:log(), -600))
		spec.ok(proc.clock() - began < 20)
	end)

	spec.test("a failed batch is logged on the node and dropped without hurting the others", { story = { "neocloud", "036" }, ac = 6 }, function(t)
		-- A batch an adapter fails is logged on that node and dropped; other adapters and the app logs are not affected.
		local node, s = t.node(), sink(spec)
		local app, names = newApp(t), names_for(t)
		local bad = "bad-" .. app
		local good = "good-" .. app
		table.insert(names, bad)
		table.insert(names, good)
		spec.eq(install(node, bad, 'return { export_batch = function() error("this adapter always fails") end }').status, 201)
		spec.eq(install(node, good, webhook(), { url = s.url .. "/ingest" }, { s.host }).status, 201)
		node:app(app, "/survives")
		spec.ok(until_(function()
			return if anyBatch(s, "survives") then true else nil
		end, 25, 0.3), "the good adapter received nothing")
		spec.ok(until_(function()
			return if spec.contains(node:log(), "this adapter always fails") then true else nil
		end, 15, 0.3), string.sub(node:log(), -600))
		spec.ok(node:wait_log(app, "tick /survives") ~= nil, "the app's own logs are unaffected")
	end)

	spec.test("exclude apps keeps the listed apps out of the batches", { story = { "neocloud", "036" }, ac = 7 }, function(t)
		-- `config.exclude_apps` keeps the listed apps out of the batches, so a sink's own destination cannot feed on itself.
		local node, s = t.node(), sink(spec)
		local names = names_for(t)
		local kept, quiet = node:unique("kept"), node:unique("quiet")
		for _, a in { kept, quiet } do
			node:deploy(a, { ["main.luau"] = PRINTER }, { apis = HTTP })
		end
		local name = "excl-" .. kept
		table.insert(names, name)
		spec.eq(install(node, name, webhook(), { url = s.url .. "/ingest", exclude_apps = { quiet } }, { s.host }).status, 201)
		clear(s.batches)
		node:app(quiet, "/from-quiet")
		node:app(kept, "/from-kept")
		spec.ok(until_(function()
			return if anyBatch(s, "from-kept") then true else nil
		end, 25, 0.3))
		proc.sleep(3)
		spec.ok(not anyBatch(s, "from-quiet"))
	end)

	spec.test("the adapters page lists name port hosts size install time and state", { story = { "neocloud", "036" }, ac = 8 }, function(t)
		-- The Adapters page lists each adapter's name, port, granted hosts, size, install time and state.
		local node, s = t.node(), sink(spec)
		local names = names_for(t)
		local name = node:unique("listed")
		table.insert(names, name)
		spec.eq(install(node, name, webhook(), { url = s.url .. "/ingest" }, { s.host }).status, 201)
		local a = adapters(node)[name]
		spec.ok(a.port == "telemetry" and spec.same(a.grants, { s.host }), spec.show(a))
		spec.ok(a.active == true and a.bytes == #webhook(), spec.show(a))
		spec.ok(a.installed_at > 1700000000 and a.sha256 ~= nil and a.sha256 ~= "", spec.show(a))
		local n = 0
		for _, x in node:mcp("list_adapters") do
			if x.name == name then
				n += 1
			end
		end
		spec.eq(n, 1)
	end)

	spec.test("an adapter script is at most 1 mib and the only port is telemetry", { story = { "neocloud", "036" }, ac = 1 }, function(t)
		-- (the script is at most 1 MiB; `telemetry` is the only port accepted in this version)
		local node = t.node()
		local big = install(node, node:unique("huge"), "return { export_batch = function() end }\n--" .. string.rep("x", 1024 * 1024 + 10))
		spec.ok(big.status == 400 or big.status == 413, big)
		local other = install(node, node:unique("otherport"), "return { export_batch = function() end }", nil, nil, { port = "traces" })
		spec.ok(other.status == 400 or other.status == 422, other)
	end)
end
