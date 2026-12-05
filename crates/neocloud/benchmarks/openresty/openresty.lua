local json = require("cjson")
local app = ngx.var.bench_app
local result

if app == "http" then
    if ngx.var.uri == "/apps/bench-http/upstream-json" then
        local client = require("resty.http").new()
        client:set_timeout(3000)
        local response = assert(client:request_uri("http://upstream/records.json"))
        assert(response.status == 200)
        if os.getenv("BENCH_OPENRESTY_JSON_MODE") == "full" then
            local doc = json.decode(response.body)
            result = { value = doc.id .. ":" .. doc.state }
        else
            local doc = require("simdjson").open(response.body)
            result = { value = doc:atPointer("/id") .. ":" .. doc:atPointer("/state") }
        end
    elseif ngx.req.get_method() == "POST" then
        ngx.req.read_body()
        local data = json.decode(ngx.req.get_body_data())
        result = { value = data.value * 2 + #data.pad }
    else
        result = { value = "ready" }
    end
elseif app == "postgres" then
    local pg = require("pgmoon").new({
        host = "postgres", database = "bench", user = "bench", password = "bench",
        pool_size = 4, backlog = 1024,
    })
    assert(pg:connect())
    local rows = assert(pg:query("SELECT value FROM nc_app_bench_postgres.bench_items WHERE id = 1"))
    assert(pg:keepalive())
    result = { value = rows[1].value }
elseif app == "redis" then
    local redis = require("resty.redis"):new()
    redis:set_timeout(3000)
    assert(redis:connect("redis", 6379))
    local value = assert(redis:get("nc:bench-redis:item"))
    assert(redis:set_keepalive(60000, 32))
    result = { value = value }
elseif app == "dynamo" then
    local dynamo = require("benchmark_dynamo")
    local reply = assert(dynamo:getItem({ TableName = "bench", Key = { id = { S = "one" } } }))
    if reply.status ~= 200 then
        error(json.encode(reply.body))
    end
    result = { value = reply.body.Item.value.S }
end

ngx.print(json.encode(result))
