local http = require("neocloud:http")
local cache = require("neocloud:cache")
local app = require("neocloud:node").app()
local cpu

if app == "tenant10" then
    local hash = require("lib:hash")
    local base64 = require("lib:base64")
    local chunk = string.rep("x", 65536)
    cpu = function()
        local digest = hash.Hasher.new("sha256")
        for _ = 1, 256 do
            digest:update(chunk)
        end
        return base64.encode(digest:digest())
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
    else
        return http.response(404)
    end
    return { app = app, value = value }
end)
