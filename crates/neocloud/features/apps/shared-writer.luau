-- Writes to and reads from OWNER's shared KV namespace `shared` (story 046): /put/<key> stores "v", /get/<key> reads it.
local http = require("neocloud:http")

http.on_request(function(req)
  local shared = require("kv://OWNER/shared")
  local key = req.path:match("^/put/(.+)$")
  if key then
    shared:put(key, "v")
    return "ok"
  end
  key = req.path:match("^/get/(.+)$")
  if key then
    if shared:get(key) == nil then return http.response(404, "none") end
    return "found"
  end
  return http.response(404, "not found")
end)
