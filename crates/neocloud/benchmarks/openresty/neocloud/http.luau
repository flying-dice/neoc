local http = require("neocloud:http")

http.on_request(function(req)
    if req.method == "POST" then
        local data = req:json()
        return { value = data:get("value") * 2 + #data:get("pad") }
    end
    return { value = "ready" }
end)
