local pgmoon = require("pgmoon")
local cjson = require("cjson")
local app = {}
local function literal(value)
    return pgmoon.Postgres.escape_literal(nil, value)
end

local function connect()
    local pg = pgmoon.new({
        host = "postgres",
        database = "feature", user = "feature_resty", password = "feature_resty",
        pool = "feature-app", pool_size = 4, backlog = 1024,
    })
    pg:settimeout(2000)
    assert(pg:connect())
    return pg
end

local function query(text, ...)
    local pg = connect()
    local rows = assert(pg:query(text, ...))
    assert(pg:keepalive())
    return rows
end

local function consume(premature)
    if premature then return end
    local messages = query([[
        SELECT msg_id::text AS msg_id, message->>'id' AS id
        FROM pgmq.read('feature_jobs', 30, 10)
    ]])
    for _, message in ipairs(messages) do
        local rows = query([[
            WITH result AS (
                INSERT INTO feature_resty.queue_result VALUES ($1) ON CONFLICT DO NOTHING
            )
            SELECT pgmq.delete('feature_jobs', $2::bigint) AS acknowledged
        ]], message.id, message.msg_id)
        assert(rows[1].acknowledged)
    end
end

local function start_minute()
    local scheduled = math.floor(ngx.now() / 60) * 60 + 60
    assert(ngx.timer.at(scheduled - ngx.now(), function(premature)
        if premature then return end
        -- Nginx schedules on millisecond ticks. Use the shared database clock
        -- to hold an early timer until the advertised UTC deadline.
        query("INSERT INTO feature_resty.cron_result (scheduled) SELECT to_timestamp(" .. scheduled .. ") "
            .. "FROM pg_sleep(GREATEST(0, " .. scheduled .. " - extract(epoch FROM clock_timestamp())))")
        start_minute()
    end))
end

function app.start()
    if ngx.worker.id() == 0 then
        if os.getenv("FEATURE_QUEUE") == "1" then
            assert(ngx.timer.every(0.5, consume))
        end
        if os.getenv("FEATURE_CRON") == "1" then
            start_minute()
        end
    end
end

function app.request()
    local path = ngx.var.uri:sub(#"/apps/feature-platform" + 1)
    local route, id = path:match("^/([a-z%-]+)/([a-z0-9%-]+)$")
    local method = ngx.req.get_method()
    if path == "/ready" then
        return ngx.print("ready")
    elseif path == "/env" then
        return ngx.print(os.getenv("FEATURE_VALUE"))
    elseif path == "/node" then
        return ngx.print(os.getenv("FEATURE_NODE"))
    elseif route == "kv" then
        local key = literal(id)
        if method == "PUT" then
            ngx.req.read_body()
            local value = assert(ngx.req.get_body_data())
            query("INSERT INTO feature_resty.kv VALUES (" .. key .. "," .. literal(value)
                .. ") ON CONFLICT (id) DO UPDATE SET value = excluded.value")
            return ngx.print(value)
        end
        local rows = query("SELECT value FROM feature_resty.kv WHERE id = " .. key)
        if rows[1] then return ngx.print(rows[1].value) end
    elseif route == "queue" and method == "POST" then
        local rows = query("SELECT pgmq.send('feature_jobs', jsonb_build_object('id', $1::text)) AS msg_id", id)
        assert(rows[1].msg_id)
        ngx.status = 202
        return ngx.print(id)
    elseif route == "queue-result" then
        local rows = query("SELECT id FROM feature_resty.queue_result WHERE id = " .. literal(id))
        if rows[1] then return ngx.print(rows[1].id) end
    elseif route == "cron" then
        local scheduled = assert(tonumber(id))
        local rows = query("SELECT extract(epoch FROM scheduled)::bigint AS scheduled, extract(epoch FROM ran)::float8 AS ran "
            .. "FROM feature_resty.cron_result WHERE scheduled = to_timestamp(" .. scheduled .. ") ORDER BY ran")
        if rows[1] then
            ngx.header.content_type = "application/json"
            return ngx.print(cjson.encode(rows))
        end
    end
    ngx.status = 404
    ngx.print("pending")
end

return app
