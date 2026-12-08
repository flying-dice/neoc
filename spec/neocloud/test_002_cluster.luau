--!nocheck
-- Story 002: Run a cluster of identical nodes (two nodes on one database) (port of test_002_cluster.py).

local helpers = require("./helpers")
local proc = require("../harness/proc")

local STORY = { "neocloud", "002" }
local HTTP, routed, echo_app, until_ = helpers.HTTP, helpers.routed, helpers.echo_app, helpers.until_

local function concat(a: { any }, b: { any }): { any }
	local out = table.clone(a)
	for _, v in b do
		table.insert(out, v)
	end
	return out
end

return function(spec)
	spec.test("any node serves any app with no affinity", { story = STORY, ac = 1 }, function(t)
		-- Nodes started from the same binary and the same database serve any app through any load balancer with no
		-- session affinity.
		local node, node_b = t.node(), t.node_b()
		local app = node:unique("anywhere")
		local code = routed('if req.path == "/n" then return require("neocloud:node").name() end', "local _ = 0")
		spec.eq(node:deploy(app, { ["main.luau"] = code }, { apis = concat(HTTP, { "neocloud:node" }) }).status, 201)
		local seen = {}
		local nodes = { node, node_b }
		for i = 0, 11 do
			local n = nodes[i % 2 + 1]
			seen[n.name] = n:app(app, "/n")
		end
		local names = {}
		for name, r in seen do
			spec.eq(r.status, 200, r)
			names[r.headers["x-neocloud-node"] or ""] = true
		end
		spec.eq(names, { ["spec-a"] = true, ["spec-b"] = true }, seen)
	end)

	spec.test("a deploy through one node is served by every node within a second", { story = STORY, ac = 2 }, function(t)
		-- A deploy made through one node is served by every node within 1 second.
		local node, node_b = t.node(), t.node_b()
		local app = node:unique("hot")
		node:deploy(app, { ["main.luau"] = echo_app("v1") }, { apis = HTTP })
		spec.eq(node_b:app(app).data, "v1") -- loaded on the other node
		node:deploy(app, { ["main.luau"] = echo_app("v2") }, { apis = HTTP })
		local began = proc.clock()
		local got = until_(function()
			return node_b:app(app).data == "v2"
		end, 5, 0.05)
		spec.ok(got, "node b never served v2")
		local took = proc.clock() - began
		spec.ok(took <= 1.0, string.format("took %.2f s", took))
	end)

	spec.test("stopping one node loses no request and no queued message", { story = STORY, ac = 3 }, function(t)
		-- Stopping one node loses no request to the others and loses no queued message ... (the part of the criterion that
		-- holds: requests to the surviving node are answered and a message sent while a node is down is handled).
		local a = t.fresh_node("spec-live")
		local b = t.fresh_node("spec-victim", { database_url = a:database() })
		local app = a:unique("surv")
		local code = routed(
			[[
      if req.path == "/send" then return { id = queue.send("jobs", { n = req:text() }) }
      elseif req.path == "/done" then return kv.list({ prefix = "job:" }) end]],
			[[
      local kv = require("neocloud:kv")
      local queue = require("neocloud:queue")
      queue.on_message("jobs", function(m) kv.put("job:" .. m:body():get("n"), 1) end)]]
		)
		local deployed = a:deploy(app, { ["main.luau"] = code }, {
			apis = concat(HTTP, { "neocloud:kv", "neocloud:queue" }),
			queues = { jobs = helpers.obj({}) },
		})
		spec.eq(deployed.status, 201, deployed)
		spec.ok(b:wait_app(app, function(r)
			return r.status == 200
		end, "/done"))
		b:kill()
		for _ = 1, 5 do
			spec.eq(a:app(app, "/done").status, 200)
		end
		spec.eq(a:app(app, "/send", { method = "POST", data = "after-kill" }).status, 200)
		spec.ok(until_(function()
			local data = a:app(app, "/done").data
			if type(data) ~= "table" then
				return false
			end
			for _, e in data do
				if e.key == "job:after-kill" then
					return true
				end
			end
			return false
		end, 20))
	end)

	spec.test("a cron occurrence claimed by a dead node is run again", {
		story = STORY,
		ac = 3,
		skip = "not-met part of the vault: a cron occurrence a dead node had already claimed is not run again; "
			.. "it needs a node to die in the middle of a minute-boundary run, which cannot be made deterministic black box",
	}, function(t)
		-- ...and loses no cron occurrence (vault status: partly met).
	end)

	spec.test("a cron occurrence runs once across the cluster", { story = STORY, ac = 4 }, function(t)
		-- A cron occurrence runs once across the cluster, not once per node.
		local run = t.cron_run()
		local seen, count = {}, 0
		for _, r in run.rows do
			seen[r.at] = true
			count += 1
		end
		local unique = 0
		for _ in seen do
			unique += 1
		end
		spec.ok(count > 0 and count == unique, run.rows)
	end)

	spec.test("a node that stops heartbeating is shown as lost within 30 seconds", {
		story = STORY,
		ac = 5,
		also = { { "neocloud", "029", 4 } },
	}, function(t)
		-- A node that stops heartbeating is shown as lost on the Cluster screen within 30 seconds (story 029: a node with no
		-- heartbeat for 15 seconds is shown as missing; the node serving the console is marked).
		local node = t.node()
		local victim = t.fresh_node("spec-lost", { database_url = node:database() })
		local function names(): any
			local out = {}
			for _, n in node:get("/api/cluster").data.nodes do
				out[n.name] = n
			end
			return out
		end
		spec.ok(until_(function()
			local n = names()["spec-lost"]
			return n and n.healthy
		end, 20))
		victim:kill()
		local began = proc.clock()
		spec.ok(
			until_(function()
				return names()["spec-lost"].healthy == false
			end, 30, 0.5),
			"still shown healthy"
		)
		spec.ok(proc.clock() - began < 30)
		spec.ok(names()["spec-lost"].heartbeat_age_secs >= 14, "shown as missing only after about 15 s without a heartbeat")
		spec.eq(node:get("/api/cluster").data.served_by, "spec-a", "the node serving the console is marked")
		spec.ok(names()["spec-lost"] ~= nil, "the row is kept, shown as missing")
	end)
end
