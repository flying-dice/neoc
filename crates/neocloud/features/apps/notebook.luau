local http = require("neocloud:http")
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")

http.on_request(function(req)
  if req.path == "/seed" then
    kv.put("k", { v = 1 })
    sql.exec("CREATE TABLE IF NOT EXISTS t (v int)")
    sql.exec("INSERT INTO t VALUES (7)")
    return "seeded"
  end
  if req.path == "/read" then
    local ok, rows = pcall(function() return sql.query("SELECT count(*)::int AS n FROM t") end)
    if not ok then return "no table" end
    return rows
  end
  return http.response(404, "not found")
end)
