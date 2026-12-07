local http = require("neocloud:http")
local kv = require("neocloud:kv")
local json = require("@neoc/json")

http.on_request(function(req)
  local key = req.path:match("^/get/(.+)$")
  if key then
    local v = kv.get(key)
    if v == nil then return http.response(404, "none") end
    return v
  end
  key = req.path:match("^/put/(.+)$")
  if key then kv.put(key, req:json()) return "ok" end
  key = req.path:match("^/ttl/(.+)$")
  if key then kv.put(key, "short", { ttl = 1.5 }) return "ok" end
  key = req.path:match("^/seed/(.+)$")
  if key then
    for i = 1, 1200 do kv.put(key .. string.format("%04d", i), i) end
    return "ok"
  end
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
  end
  return http.response(404, "not found")
end)
