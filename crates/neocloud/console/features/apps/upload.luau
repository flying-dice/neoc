--[==[neoc-bundle 1
{"apis":["neocloud:http"]}
]==]
require("neocloud:http").on_request(function() return "pong from the uploaded package" end)
