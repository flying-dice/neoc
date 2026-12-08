--!nocheck
-- Story 021: Store values by key. Criteria 2, 3 and 4 are specified in crates/neocloud/features/021-*.feature; criterion 1
-- needs a second node.

local helpers = require("./helpers")

local STORY = { "neocloud", "021" }
local HTTP, routed = helpers.HTTP, helpers.routed
local KV = { "neocloud:http", "neocloud:kv", "@neoc/json" }

local CODE = routed(
	[[
  local key = req.path:match("^/get/(.+)$")
  if key then local v = kv.get(key) if v == nil then return http.response(404, "none") end return v end
  key = req.path:match("^/put/(.+)$")
  if key then kv.put(key, req:json()) return "ok" end
  key = req.path:match("^/ttl/(.+)$")
  if key then kv.put(key, "short", { ttl = 1.5 }) return "ok" end
  local prefix, limit = req.path:match("^/list/([^/]*)/?(%d*)$")
  if prefix then
    if limit ~= "" then return kv.list({ prefix = prefix, limit = tonumber(limit) }) end
    return kv.list({ prefix = prefix })
  end
  if req.path == "/kind" then
    local v = kv.get("doc")
    local out = json.object()
    out:set("kind", type(v))
    out:set("is_table", type(v) == "table")
    return out
  end]],
	'local kv = require("neocloud:kv")\nlocal json = require("@neoc/json")'
)

-- the module-scoped `app` fixture of the Python file: deployed once, on first use
local appName: string? = nil
local function app(t: any): string
	if appName == nil then
		local node = t.node()
		local name = node:unique("kv")
		local r = node:deploy(name, { ["main.luau"] = CODE }, { apis = KV })
		assert(r.status == 201, tostring(r))
		appName = name
	end
	return appName :: string
end

return function(spec)
	spec.test("a value put on one node is read on another straight away", { story = STORY, ac = 1 }, function(t)
		local node, node_b = t.node(), t.node_b()
		local name = app(t)
		spec.eq(node:app(name, "/put/shared", { method = "POST", json = { n = 1 } }).text, "ok")
		local got = node_b:app(name, "/get/shared")
		spec.ok(got.status == 200 and spec.same(got.data, { n = 1 }), got)
		spec.eq(got.headers["x-neocloud-node"], "spec-b")
		node_b:app(name, "/put/shared", { method = "POST", json = { n = 2 } })
		spec.eq(node:app(name, "/get/shared").data, { n = 2 })
	end)
end
