local hyper = require("vnd:hyper")
local net = require("std:net")
local server = assert(hyper.serve(assert(net.TcpListener.bind("127.0.0.1:0")), function(request)
    if request.path == "/echo" then
        return { status = 200, body = request.body, headers = { ["x-method"] = request.method } }
    elseif request.path == "/redirect" then
        return { status = 302, headers = { location = "/ready" } }
    end
    return { status = 200, body = "ready" }
end))
local base = "http://" .. assert(server:addr())
local body = string.rep("abcdefghijklmnop", 512)
local echo = base .. "/echo"
local redirect = base .. "/redirect"
local cap = { max_body = #body - 1 }
local _, limited = hyper.post(echo, body, cap)
assert(limited.kind == "too_large")
local _, invalid = hyper.get("not a url")
assert(invalid.kind == "invalid_url")

return {
    { "loopback-post-8-kib", function()
        local response = assert(hyper.post(echo, body))
        return server ~= nil and response.status == 200 and response.headers["x-method"] == "POST" and response.body == body
    end, true },
    { "loopback-redirect", function()
        local response = assert(hyper.get(redirect))
        return server ~= nil and response.status == 200 and response.body == "ready" and response.url == base .. "/ready"
    end, true },
}
