--!nocheck
-- Story 029: See the cluster (the data behind the Cluster screen).

local helpers = require("./helpers")

local STORY = { "neocloud", "029" }

return function(spec)
	spec.test("each node has a last heartbeat loaded apps and native modules", { story = STORY, ac = 1 }, function(t)
		-- The Cluster screen lists each node with its last heartbeat, loaded apps and native modules (each loaded app shows
		-- its VMs, memory, idle time and where it loaded from).
		local node, node_b = t.node(), t.node_b()
		local app = node:unique("shown")
		node:deploy(app, { ["main.luau"] = helpers.echo_app("x") }, { apis = helpers.HTTP })
		spec.eq(node:app(app).status, 200)
		local function mine()
			local nodes = {}
			for _, n in node:get("/api/cluster").data.nodes do
				nodes[n.name] = n
			end
			return if ((nodes["spec-a"] or {}).loaded or {})[app] ~= nil then nodes else nil
		end
		local nodes = helpers.until_(mine, 15, 0.5)
		spec.ok(nodes, "the loaded app never showed in the cluster view")
		local me = nodes["spec-a"]
		spec.ok(
			me.healthy == true and me.heartbeat_age_secs >= 0 and me.heartbeat_age_secs < 15 and spec.same(me.native, {}),
			me
		)
		local loaded = me.loaded[app]
		spec.eq(loaded.revision, node:get("/api/apps").data.apps[app])
		for _, key in { "vms", "memory_bytes", "idle_secs", "load_ms", "loaded_from", "revision" } do
			spec.ok(loaded[key] ~= nil, loaded)
		end
		local from = loaded.loaded_from
		-- python: `vms >= 1 and loaded_from in (...) or loaded_from` (any non-empty loaded_from)
		spec.ok(
			(loaded.vms >= 1 and (from == "store" or from == "cache" or from == "bundle cache")) or (from ~= nil and from ~= ""),
			loaded
		)
		spec.ok(nodes["spec-b"] ~= nil and nodes["spec-b"].healthy == true, nodes)
		spec.ok(node_b ~= nil)
	end)

	spec.test("the limits and the active adapters are shown", { story = STORY, ac = 2 }, function(t)
		-- Limits (call time, memory, VMs per app, idle time) and the active adapters are shown.
		local node, limits_node = t.node(), t.limits_node()
		local p = node:get("/api/platform").data
		spec.eq(p.limits, {
			call_budget_ms = 10000,
			vm_memory_mb = 64,
			pool_size = 2,
			idle_evict_secs = 120,
			bundle_bytes = 8 * 1024 * 1024,
		})
		for _, key in { "kv", "sql", "cache", "queue", "secrets", "bundles", "telemetry" } do
			spec.ok(p.adapters[key] ~= nil, p.adapters)
		end
		local q = limits_node:get("/api/platform").data.limits
		spec.eq({ q.call_budget_ms, q.vm_memory_mb, q.pool_size, q.idle_evict_secs }, { 1000, 16, 1, 4 })
		spec.eq(limits_node:get("/api/cluster").data.served_by, "spec-limits")
	end)
end
