-- An app that answers with the method and the body it was sent.
local http = require("neocloud:http")
http.on_request(function(req) return req.method .. " got " .. req:text() end)
