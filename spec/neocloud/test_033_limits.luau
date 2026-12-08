--!nocheck
-- Story 033: Keep an app within limits.

local helpers = require("./helpers")
local proc = require("../harness/proc")
local target = require("../harness/target")

local STORY = { "neocloud", "033" }
local HTTP, clean_env, echo_app, routed, until_ = helpers.HTTP, helpers.clean_env, helpers.echo_app, helpers.routed, helpers.until_
local submit, map = helpers.submit, helpers.map

local HOG = routed(
	[[
  if req.path == "/spin" then while true do end end
  if req.path == "/memory" then
    local t = {}
    for i = 1, 1e8 do t[i] = string.rep("x", 1024) .. i end
    return "allocated"
  end
  if req.path == "/ok" then return "fine" end
  if req.path == "/size" then return tostring(#req:text()) end]],
	"local _ = 0"
)

-- the module-scoped `hog` fixture: deployed once on the limits node, on first use
local hogName: string? = nil
local function hog(t: any): string
	if hogName == nil then
		local limits_node = t.limits_node()
		local name = limits_node:unique("hog")
		local r = limits_node:deploy(name, { ["main.luau"] = HOG }, { apis = HTTP })
		assert(r.status == 201, tostring(r))
		hogName = name
	end
	return hogName :: string
end

local function concat(a, b)
	local out = table.clone(a)
	for _, v in b do
		table.insert(out, v)
	end
	return out
end

return function(spec)
	spec.test("a call over the time budget is stopped and answered with an error", { story = STORY, ac = 1 }, function(t)
		-- A call over the time budget (10 seconds by default; here 1) is stopped and answered with an error.
		local limits_node = t.limits_node()
		local app = hog(t)
		local began = proc.clock()
		local r = limits_node:app(app, "/spin")
		local took = proc.clock() - began
		spec.ok(r.status == 500 and spec.contains(r.error, "time budget exceeded"), r)
		spec.ok(took >= 0.8 and took <= 6, took)
		spec.eq(limits_node:app(app, "/ok").text, "fine", "the app keeps serving")
	end)

	spec.test("the default call budget is ten seconds", { story = STORY, ac = 1 }, function(t)
		-- A call over the time budget (10 seconds by default ...).
		spec.eq(t.node():get("/api/platform").data.limits.call_budget_ms, 10000)
	end)

	spec.test("a vm over its heap budget is stopped without affecting other apps", { story = STORY, ac = 2 }, function(t)
		-- A VM over its heap budget (64 MiB by default; here 16) is stopped without affecting other apps.
		local limits_node = t.limits_node()
		local app = hog(t)
		local other = limits_node:unique("neighbour")
		limits_node:deploy(other, { ["main.luau"] = echo_app("neighbour") }, { apis = HTTP })
		local bad = submit(function()
			return limits_node:app(app, "/memory")
		end)
		proc.sleep(0.2)
		spec.eq(limits_node:app(other).text, "neighbour")
		local r = bad:result(60)
		spec.ok(r.status == 500 and spec.contains(string.lower(r.error), "memory"), r)
		spec.eq(limits_node:app(app, "/ok").text, "fine")
		spec.eq(limits_node:app(other).text, "neighbour")
	end)

	spec.test("the default heap is 64 mib", { story = STORY, ac = 2 }, function(t)
		-- (the default heap budget)
		spec.eq(t.node():get("/api/platform").data.limits.vm_memory_mb, 64)
	end)

	spec.test("at most two vms per app per node by default", { story = STORY, ac = 3 }, function(t)
		-- At most 2 VMs per app per node by default.
		local node, limits_node = t.node(), t.limits_node()
		hog(t)
		spec.eq(node:get("/api/platform").data.limits.pool_size, 2)
		local app = node:unique("pool")
		node:deploy(app, { ["main.luau"] = echo_app("p") }, { apis = HTTP })
		local indices = {}
		for i = 1, 24 do
			table.insert(indices, i)
		end
		for _, r in map(indices, function()
			return node:app(app)
		end, 8) do
			spec.eq(r.status, 200, r)
		end
		local vms = until_(function()
			local loaded = node:get("/api/cluster").data.nodes[1].loaded
			local entry = loaded[app]
			return if entry then entry.vms else nil
		end, 15, 0.5)
		spec.ok(vms and vms <= 2, vms)
		spec.eq(limits_node:get("/api/platform").data.limits.pool_size, 1)
	end)

	spec.test("limits are settable by flag or environment variable", { story = STORY, ac = 4 }, function(t)
		-- Limits are settable by flag or environment variable (and keep their floors: call budget at least 100 ms, heap 8 MiB
		-- to 4 GiB, 1 to 32 VMs).
		local n = t.fresh_node("spec-limitflags", { args = { "--call-budget-ms", "2500", "--pool-size", "3" }, env = { NEOCLOUD_VM_MEMORY_MB = "32" } })
		spec.eq(n:get("/api/platform").data.limits, {
			call_budget_ms = 2500,
			vm_memory_mb = 32,
			pool_size = 3,
			idle_evict_secs = 120,
			bundle_bytes = 8 * 1024 * 1024,
		})
	end)

	for _, case in { { "--call-budget-ms", "99" }, { "--vm-memory-mb", "7" }, { "--vm-memory-mb", "4097" }, { "--pool-size", "0" }, { "--pool-size", "33" } } do
		local flag, value = case[1], case[2]
		spec.test(`a limit outside its range is refused at start [{flag}-{value}]`, { story = STORY, ac = 4 }, function(t)
			-- ...the call budget has a floor of 100 ms, the heap runs from 8 MiB to 4 GiB, VMs per app 1 to 32.
			local r = proc.run(
				{ t.neocloud_bin(), "serve", "--listen", "127.0.0.1:0", "--data-dir", t:tmp(), flag, value },
				{ env = clean_env(), timeout = 30 }
			)
			spec.ok(r.code ~= 0 and spec.contains(r.stderr, flag), r.stderr)
		end)
	end

	spec.test("a request body over 8 mib is refused with 413", { story = STORY, ac = 5 }, function(t)
		-- A request body over 8 MiB is refused with 413.
		local node = t.node()
		hog(t)
		local app = node:unique("body")
		node:deploy(app, { ["main.luau"] = HOG }, { apis = HTTP })
		local big = node:app(app, "/size", { method = "POST", data = string.rep("a", 9 * 1024 * 1024) })
		spec.eq(big.status, 413, big)
		local ok = node:app(app, "/size", { method = "POST", data = string.rep("a", 7 * 1024 * 1024) })
		spec.ok(ok.status == 200 and ok.text == tostring(7 * 1024 * 1024), ok)
	end)

	spec.test("one revisions files over 8 mib are refused at deploy", { story = STORY, ac = 5 }, function(t)
		-- ...one revision's Luau and `public/` files over 8 MiB are refused at deploy.
		local node = t.node()
		local r = node:deploy(node:unique("heavy"), {
			["main.luau"] = echo_app(),
			["public/a.txt"] = string.rep("a", 5 * 1024 * 1024),
			["public/b.txt"] = string.rep("b", 4 * 1024 * 1024),
		})
		spec.ok(r.status == 400 and spec.contains(r.error, "the bundle exceeds 8 MiB"), r)
	end)

	for _, limit in { 1, 3 } do
		spec.test(`http concurrency bounds suspended handlers in one vm [{limit}]`, { story = STORY, ac = 7 }, function(t)
			local limits_node = t.limits_node()
			local app = limits_node:unique("overlap")
			local source = routed(
				[[
        active += 1
        peak = math.max(peak, active)
        task.wait(0.05)
        active -= 1
        return { path = req.path, peak = peak }
    ]],
				'local task = require("@neoc/task"); local active, peak = 0, 0'
			)
			local r = limits_node:deploy(app, { ["main.luau"] = source }, { apis = concat(HTTP, { "@neoc/task" }), http_concurrency = limit })
			spec.eq(r.status, 201, r)
			local indices = {}
			for i = 0, 8 do
				table.insert(indices, i)
			end
			local replies = map(indices, function(i)
				return limits_node:app(app, `/req{i}`)
			end, 9)
			local peak = 0
			for i, reply in replies do
				spec.eq(reply.data.path, `/req{i - 1}`, reply)
				peak = math.max(peak, reply.data.peak)
			end
			spec.eq(peak, limit)
		end)
	end

	spec.test("an overlapping request keeps its own deadline", { story = STORY, ac = 7 }, function(t)
		local limits_node = t.limits_node()
		local app = limits_node:unique("overlap-budget")
		local source = routed(
			[[
        if req.path == "/loop" then looping = true; while true do end end
        if req.path == "/probe" then return tostring(looping) end
        task.wait(0.75)
        return req.path
    ]],
			'local task = require("@neoc/task"); local looping = false'
		)
		local r = limits_node:deploy(app, { ["main.luau"] = source }, { apis = concat(HTTP, { "@neoc/task" }), http_concurrency = 3 })
		spec.eq(r.status, 201, r)
		local loop = submit(function()
			return limits_node:app(app, "/loop")
		end)
		spec.ok(until_(function()
			return limits_node:app(app, "/probe").text == "true"
		end, 3, 0.02))
		spec.ok(not loop:done())
		proc.sleep(0.4)
		local survivor = submit(function()
			return limits_node:app(app, "/survivor")
		end)
		spec.has(loop:result(3).error, "time budget exceeded")
		spec.eq(survivor:result(3).text, "/survivor")
	end)

	spec.test("cpu bound handler yields to a neighbour and keeps its admission slot", { story = STORY, ac = 6 }, function(t)
		-- A CPU-bound handler gives its host worker to another app while retaining its slot and deadline. Script-owned
		-- coroutines preserve their original yielded and returned values.
		local n = t.fresh_node("spec-cooperative", {
			args = { "--call-budget-ms", "2500", "--pool-size", "1" },
			env = { TOKIO_WORKER_THREADS = "1" },
		})
		local busy = n:unique("cooperative")
		local neighbour = n:unique("neighbour")
		local source = routed(
			[[
        if req.path == "/busy" then
            sql.exec("INSERT INTO started VALUES (true)")
            print("CPU loop entered")
            while true do end
        end
        local child = coroutine.create(function()
            coroutine.yield("pause")
            return "finished"
        end)
        local first_ok, first = coroutine.resume(child)
        local second_ok, second = coroutine.resume(child)
        assert(first_ok and second_ok)
        return first .. ":" .. second
    ]],
			[[
        local sql = require("neocloud:sql")
        sql.exec("CREATE TABLE IF NOT EXISTS started (running bool)")
    ]]
		)
		local d1 = n:deploy(busy, { ["main.luau"] = source }, { apis = concat(HTTP, { "neocloud:sql" }), http_concurrency = 1 })
		spec.eq(d1.status, 201, d1)
		local d2 = n:deploy(neighbour, { ["main.luau"] = echo_app("neighbour") }, { apis = HTTP })
		spec.eq(d2.status, 201, d2)
		spec.eq(n:app(neighbour).text, "neighbour")
		spec.eq(n:app(busy).text, "pause:finished")
		local began = proc.clock()
		local active = submit(function()
			return n:app(busy, "/busy")
		end)
		local observations = {}
		local function handler_started()
			if target.isDocker() then
				-- This log comes from Lua after the SQL future completes. Read it out of band to keep the marker out of the
				-- HTTP worker probe.
				local count = n.stack:psql(`SELECT count(*) FROM logs WHERE app = '{busy}' AND message = 'CPU loop entered'`)
				table.insert(observations, count)
				return count == "1"
			end
			local messages = {}
			for _, entry in n:logs(busy) do
				table.insert(messages, entry.message)
			end
			table.insert(observations, messages)
			return table.find(messages, "CPU loop entered") ~= nil
		end
		if not until_(handler_started, 5, 0.02) then
			spec.fail("the CPU loop was not entered: " .. spec.show(observations[#observations]) .. "\n" .. tostring(active:result(5)))
		end
		spec.ok(not active:done(), "the CPU-bound request ended before the neighbouring request could be tested")
		local waiting = submit(function()
			return n:app(busy)
		end)
		for _ = 1, 3 do
			spec.eq(n:app(neighbour).text, "neighbour")
			spec.ok(not active:done())
			spec.ok(not waiting:done(), "the busy route released its admission slot")
			proc.sleep(0.05)
		end
		local exhausted = active:result(7)
		spec.ok(exhausted.status == 500 and spec.contains(exhausted.error, "time budget exceeded"), exhausted)
		local elapsed = proc.clock() - began
		spec.ok(elapsed >= 2.1 and elapsed <= 5, elapsed)
		spec.eq(waiting:result(7).text, "pause:finished")
	end)
end
