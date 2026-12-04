local http = require("neocloud:http")
local cache = require("neocloud:cache")

http.on_request(function()
    return { value = cache.get("item") }
end)
