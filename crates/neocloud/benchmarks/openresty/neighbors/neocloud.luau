local http = require("neocloud:http")
local cache = require("neocloud:cache")
local app = require("neocloud:node").app()
local cpu
local io

if app == "tenant10" then
    local hash = require("@neoc/hash")
    local base64 = require("@neoc/base64")
    local client = require("@neoc/http")
    local chunk = string.rep("x", 65536)
    cpu = function()
        local digest = hash.Hasher.new("sha256")
        for _ = 1, 256 do
            digest:update(chunk)
        end
        return base64.encode(digest:digest())
    end
    io = function()
        local response = assert(client.fetch("http://io-upstream:8080/slow", { timeout = 3 }))
        assert(response.ok)
        return assert(response:json()):get("value")
    end
end

http.on_request(function(req)
    local value
    if req.path == "/status" then
        value = "ready"
    elseif req.path == "/json" and req.method == "POST" then
        local data = req:json()
        value = data:get("value") * 2 + #data:get("pad")
    elseif req.path == "/cache" then
        value = cache.get("item")
    elseif req.path == "/cpu" and cpu then
        value = cpu()
    elseif req.path == "/io" and io then
        value = io()
    else
        return http.response(404)
    end
    return { app = app, value = value }
end)
