local http = require("neocloud:http")
local env = require("neocloud:env")
local node = require("neocloud:node")
local kv = require("neocloud:kv")
local sql = require("neocloud:sql")
local queue = require("neocloud:queue")
local cron = require("neocloud:cron")

sql.exec("CREATE TABLE IF NOT EXISTS queue_result (id text PRIMARY KEY)")
sql.exec("CREATE TABLE IF NOT EXISTS cron_result (scheduled timestamptz NOT NULL, ran timestamptz NOT NULL DEFAULT clock_timestamp())")

queue.on_message("work", function(message)
    sql.exec("INSERT INTO queue_result VALUES ($1) ON CONFLICT DO NOTHING", { message:body():get("id") })
end)

cron.on_schedule(function(expression, scheduled_time)
    assert(expression == "* * * * *")
    sql.exec("INSERT INTO cron_result (scheduled) VALUES (to_timestamp($1::bigint))", { scheduled_time })
end)

http.on_request(function(req)
    local route, id = string.match(req.path, "^/([a-z%-]+)/([a-z0-9%-]+)$")
    if req.path == "/ready" then
        return "ready"
    elseif req.path == "/env" then
        return env.get("FEATURE_VALUE")
    elseif req.path == "/node" then
        return node.name()
    elseif route == "kv" then
        if req.method == "PUT" then
            local value = req:text()
            kv.put(id, value)
            return value
        end
        local value = kv.get(id)
        if value ~= nil then
            return value
        end
    elseif route == "queue" and req.method == "POST" then
        queue.send("work", { id = id })
        return http.response(202, id)
    elseif route == "queue-result" then
        local rows = sql.query("SELECT id FROM queue_result WHERE id = $1", { id })
        local row = rows:get(1)
        if row then
            return row:get("id")
        end
    elseif route == "cron" then
        local rows = sql.query("SELECT extract(epoch FROM scheduled)::bigint AS scheduled, extract(epoch FROM ran)::float8 AS ran FROM cron_result WHERE scheduled = to_timestamp($1::bigint) ORDER BY ran", { tonumber(id) })
        if rows:get(1) then
            return rows
        end
    end
    return http.response(404, "pending")
end)
