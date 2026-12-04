local json = require("cjson")
local app = ngx.var.app
local operation = ngx.var.operation
local value

if operation == "status" then
    value = "ready"
elseif operation == "json" and ngx.req.get_method() == "POST" then
    ngx.req.read_body()
    local data = json.decode(ngx.req.get_body_data())
    value = data.value * 2 + #data.pad
elseif operation == "cache" then
    local redis = require("resty.redis"):new()
    redis:set_timeout(3000)
    assert(redis:connect("redis", 6379))
    value = assert(redis:get("nc:" .. app .. ":item"))
    assert(redis:set_keepalive(60000, 64))
elseif operation == "cpu" and app == "tenant10" then
    local digest = assert(require("resty.openssl.digest").new("sha256"))
    local chunk = require("neighbor_chunk")
    for _ = 1, 256 do
        assert(digest:update(chunk))
    end
    value = ngx.encode_base64(assert(digest:final()))
elseif operation == "io" and app == "tenant10" then
    local client = require("resty.http").new()
    client:set_timeout(3000)
    local response = assert(client:request_uri("http://io-upstream:8080/slow"))
    assert(response.status == 200)
    value = json.decode(response.body).value
else
    return ngx.exit(404)
end

ngx.print(json.encode({ app = app, value = value }))
