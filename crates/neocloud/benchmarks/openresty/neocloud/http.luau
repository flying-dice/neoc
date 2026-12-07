local http = require("neocloud:http")
local client = require("@neoc/http")
local env = require("neocloud:env")
local fields = { "id", "state" }
local selective = env.get("UPSTREAM_JSON_MODE") == "select"

http.on_request(function(req)
    if req.path == "/upstream-json" then
        local response = assert(client.fetch("http://upstream/records.json", { timeout = 3 }))
        assert(response.ok)
        local doc
        if selective then
            doc = assert(response:json_fields(fields))
        else
            doc = assert(response:json())
        end
        return { value = doc:get("id") .. ":" .. doc:get("state") }
    end
    if req.method == "POST" then
        local data = req:json()
        return { value = data:get("value") * 2 + #data:get("pad") }
    end
    return { value = "ready" }
end)
