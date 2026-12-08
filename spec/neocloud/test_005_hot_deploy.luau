--!nocheck
-- Story 005: Deploy live on every node at once (port of test_005_hot_deploy.py).

local helpers = require("./helpers")
local proc = require("../harness/proc")

local STORY = { "neocloud", "005" }
local HTTP, echo_app, routed, until_ = helpers.HTTP, helpers.echo_app, helpers.routed, helpers.until_

local SLOW = routed([[
  if req.path == "/slow" then
    require("neocloud:sql").query("SELECT pg_sleep(1.5)")
    return "old"
  end
  if req.path == "/" then return "old" end]])

local function ok200(r: any): boolean
	return r.status == 200
end

return function(spec)
	spec.test("the next request on any node is answered by the new revision within a second", { story = STORY, ac = 1 }, function(t)
		-- After a deploy, the next request on any node is answered by the new revision within 1 second.
		local node, node_b = t.node(), t.node_b()
		local app = node:unique("swap")
		node:deploy(app, { ["main.luau"] = echo_app("one") }, { apis = HTTP })
		for _, n in { node, node_b } do
			spec.eq(n:app(app).data, "one")
		end
		node:deploy(app, { ["main.luau"] = echo_app("two") }, { apis = HTTP })
		local began = proc.clock()
		for _, n in { node, node_b } do
			spec.ok(
				until_(function()
					return n:app(app).data == "two"
				end, 3, 0.05),
				n.name .. " still on the old revision"
			)
		end
		spec.ok(proc.clock() - began <= 1.0, string.format("took %.2f s", proc.clock() - began))
	end)

	spec.test("a request running when the deploy lands finishes on the old revision", { story = STORY, ac = 2 }, function(t)
		-- A request already running when the deploy lands finishes on the old revision.
		local node = t.node()
		local app = node:unique("inflight")
		local apis = { "neocloud:http", "neocloud:sql" }
		node:deploy(app, { ["main.luau"] = SLOW }, { apis = apis })
		spec.eq(node:app(app).data, "old")
		-- the slow request runs in the background (the python test used a thread): curl prints the body, then the status
		local bg = proc.spawn({
			"curl", "-sS", "--noproxy", "*", "-m", "20", "-w", "\n%{http_code}", `{node.url}/apps/{app}/slow`,
		})
		proc.sleep(0.4)
		node:deploy(app, { ["main.luau"] = spec.replace(SLOW, '"old"', '"new"') }, { apis = apis })
		local rc = proc.wait(bg, 25)
		local out = proc.stdout(bg)
		spec.eq(rc, 0, out .. proc.stderr(bg))
		local body, status = string.match(out, "^(.*)\n(%d+)$")
		spec.ok(status == "200" and body == "old", out)
		spec.ok(
			node:wait_app(app, function(r)
				return r.data == "new"
			end),
			"the new revision never took over"
		)
	end)

	spec.test("a deploy that fails to load leaves the live revision serving", { story = STORY, ac = 3 }, function(t)
		-- A deploy that fails to load leaves the live revision serving.
		local node = t.node()
		local app = node:unique("survivor")
		local good = node:deploy(app, { ["main.luau"] = echo_app("good") }, { apis = HTTP })
		spec.eq(node:app(app).data, "good")
		local bad = node:deploy(app, { ["main.luau"] = 'require("neocloud:http")\nerror("boom at load")' }, { apis = HTTP })
		spec.eq(bad.status, 201)
		local want = `{string.sub(bad.data.revision, 1, 8)} failed to load: still serving {string.sub(good.data.revision, 1, 8)}`
		spec.ok(
			node:wait_log(app, function(m)
				return spec.contains(m, want)
			end),
			"the log does not say the old revision still serves"
		)
		for _ = 1, 5 do
			local a = node:app(app)
			spec.ok(a.status == 200 and a.data == "good", a)
		end
	end)

	spec.test("a first revision that fails to load answers 502 and says why until a good one is deployed", { story = STORY, ac = 3 }, function(t)
		-- ...a node that has never loaded the app has nothing to keep serving: a first revision that fails to load answers
		-- 502 on every node and says why in the app's log, and the next good deploy serves at once.
		local node, node_b = t.node(), t.node_b()
		local app = node:unique("neverloaded")
		local bad = node:deploy(app, { ["main.luau"] = 'require("neocloud:http")\nerror("boom at first load")' }, { apis = HTTP })
		spec.eq(bad.status, 201)
		for _, n in { node, node_b } do
			local r = n:app(app)
			spec.eq(r.status, 502, n.name .. ": " .. tostring(r))
		end
		local rev = string.sub(bad.data.revision, 1, 8)
		spec.ok(node:wait_log(app, rev .. " failed to load: .*boom at first load"))
		spec.eq(node:deploy(app, { ["main.luau"] = echo_app("fixed") }, { apis = HTTP }).status, 201)
		for _, n in { node, node_b } do
			spec.ok(
				until_(function()
					return n:app(app).data == "fixed"
				end, 5, 0.1),
				n.name
			)
		end
	end)

	spec.test("a node that never served the app loads it on first request and unloads it when idle", { story = STORY, ac = 4 }, function(t)
		-- A node that has never served the app loads it on its first request and unloads it after 120 seconds idle
		-- (configurable: here --idle-evict-secs 4).
		local n = t.limits_node()
		local app = n:unique("lazy")
		n:deploy(app, { ["main.luau"] = echo_app("lazy") }, { apis = HTTP })
		local function loaded(): boolean
			-- `loaded` is an object keyed by app name (python: `app in dict`)
			return n:get("/api/cluster").data.nodes[1].loaded[app] ~= nil
		end
		spec.eq(n:get("/api/platform").data.limits.idle_evict_secs, 4)
		spec.ok(not loaded(), "loaded before any request")
		spec.eq(n:app(app).data, "lazy")
		spec.ok(until_(loaded, 12, 0.5), "not loaded by its first request (the cluster view follows the 5 s heartbeat)")
		spec.ok(
			until_(function()
				return not loaded()
			end, 60, 1.0),
			"never unloaded after going idle"
		)
		spec.eq(n:app(app).data, "lazy", "an unloaded app must load again on the next request")
	end)
end
