-- Exercises the MVP platform: cache (Valkey API), SQL (a schema per app), logs, and the sandbox.
local http = require("neocloud:http")
local cache = require("neocloud:cache")
local sql = require("neocloud:sql")
local node = require("neocloud:node")
local json = require("lib:json")

local routes = {}

routes["/cache"] = function()
	cache.set("greeting", "hello", { ex = 60 })
	local counter = cache.incr("counter")
	cache.hset("user:1", { name = "Ada", role = "admin" })
	cache.zadd("board", 10, "ada")
	cache.zadd("board", 30, "grace")
	cache.zadd("board", 20, "linus")
	local allowed, remaining = cache.rate_limit("limit:demo", 3, 60)
	local out = json.object()
	out:set("greeting", cache.get("greeting"))
	out:set("ttl", cache.ttl("greeting"))
	out:set("counter", counter)
	out:set("user", cache.hgetall("user:1")) -- a handle, kept as one document
	out:set("top", cache.zrange("board", 0, 1, { rev = true }))
	out:set("score", cache.zscore("board", "linus"))
	out:set("locked", cache.lock("job-lock", 5))
	out:set("locked_again", cache.lock("job-lock", 5))
	out:set("allowed", allowed)
	out:set("remaining", remaining)
	out:set("set_nx", cache.set("only-new", "x", { nx = true }) ~= nil)
	return out
end

routes["/sql"] = function()
	sql.exec("CREATE TABLE IF NOT EXISTS notes (id serial PRIMARY KEY, text text NOT NULL, at timestamptz DEFAULT now())")
	local inserted = sql.query("INSERT INTO notes (text) VALUES ($1) RETURNING id, text", { "written by " .. node.name() })
	local ok = pcall(sql.batch, {
		{ sql = "INSERT INTO notes (text) VALUES ($1)", params = { "in a batch" } },
		{ sql = "INSERT INTO notes (text) VALUES (NULL)" }, -- violates NOT NULL: the whole batch rolls back
	})
	local count = sql.query("SELECT count(*)::int AS n FROM notes"):get(1):get("n")
	local isolated = pcall(sql.query, "SELECT count(*) FROM public.apps") -- the platform's tables are not visible
	local out = json.object()
	out:set("inserted", inserted:get(1))
	out:set("batch_failed", not ok)
	out:set("count", count)
	out:set("can_see_platform", isolated)
	return out
end

routes["/log"] = function()
	print("printed from " .. node.name())
	require("lib:log").new({}):warn("a warning from the app")
	return { logged = true }
end

routes["/spin"] = function()
	while true do end -- a runaway loop: stopped by the time budget
end

routes["/fs"] = function()
	local ok, err = pcall(require, "std:fs")
	return { allowed = ok, error = tostring(err) }
end

routes["/memory"] = function()
	local t = {}
	for i = 1, 1e8 do
		t[i] = string.rep("x", 1024) .. i
	end
	return { size = #t }
end

routes["/version"] = function()
	return { version = "v1", revision = node.revision() }
end

routes["/echo"] = function(req)
	-- the body is parsed into one Rust-held document and handed straight back
	return req:json()
end

http.on_request(function(req)
	local handler = routes[req.path]
	if handler == nil then
		return http.response(404, { error = "not found" })
	end
	return handler(req)
end)
