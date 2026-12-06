local http = require("neocloud:http")

http.on_request(function()
  local ok, problem = pcall(function() require("kv://OWNER/shared"):get("key") end)
  if ok then return "available" end
  return http.response(403, { error = tostring(problem) })
end)
