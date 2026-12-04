local http = require("neocloud:http")
local sql = require("neocloud:sql")

http.on_request(function(req)
    if req.path == "/seed" then
        sql.exec("CREATE TABLE IF NOT EXISTS bench_items (id int PRIMARY KEY, value text NOT NULL)")
        sql.exec("INSERT INTO bench_items VALUES (1, 'ready') ON CONFLICT DO NOTHING")
    end
    local rows = sql.query("SELECT value FROM bench_items WHERE id = 1")
    return { value = rows:get(1):get("value") }
end)
