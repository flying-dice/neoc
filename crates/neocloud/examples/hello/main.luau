-- A NeoCloud app: HTTP, KV, a queue with retries and dead letters, cron, variables and secrets.
-- Reference-first: the request is a handle, JSON values stay @neoc/json handles; only small replies are tables.
local http = require("neocloud:http")
local kv = require("neocloud:kv")
local queue = require("neocloud:queue")
local cron = require("neocloud:cron")
local env = require("neocloud:env")
local node = require("neocloud:node")
local json = require("@neoc/json")

local VERSION = "v1"

http.on_request(function(req)
	local path = req.path
	if path == "/" then
		return {
			app = node.app(),
			version = VERSION,
			revision = node.revision(),
			node = node.name(),
			greeting = env.get("GREETING"),
			has_secret = env.get("API_KEY") ~= nil,
		}
	elseif path == "/count" then
		-- state lives in KV, not in the VM, so every node sees the same count
		local hits = (kv.get("hits") or 0) + 1
		kv.put("hits", hits)
		return { hits = hits, node = node.name() }
	elseif path == "/cache" then
		kv.put("short-lived", "here", { ttl = 2 })
		return { stored = kv.get("short-lived") }
	elseif path == "/jobs" and req.method == "POST" then
		return http.response(202, { queued = queue.send("jobs", { task = req:text() }) })
	elseif path == "/jobs" then
		-- one document built from handles: the KV listing is never unpacked into tables
		local out = json.object()
		out:set("done", kv.list({ prefix = "job:" }))
		out:set("ticks", kv.get("ticks"))
		local last = kv.get("last_tick")
		if last ~= nil then
			out:set("last_tick", last)
		end
		return out
	elseif path == "/boom" then
		error("boom")
	end
	return http.response(404, { error = "not found", path = path })
end)

-- a message whose task contains "fail" raises: it is retried, then dead-lettered
queue.on_message("jobs", function(message)
	local task = message:body():get("task")
	if string.find(task, "fail", 1, true) then
		error("cannot process " .. task)
	end
	kv.put("job:" .. task, { node = node.name(), attempts = message.attempts })
end)

-- every minute, exactly one node runs this
cron.on_schedule(function(expression, scheduled_time)
	kv.put("ticks", (kv.get("ticks") or 0) + 1)
	kv.put("last_tick", { node = node.name(), at = scheduled_time })
end)
