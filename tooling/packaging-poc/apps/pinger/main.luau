local http = require("@neocloud/http")
http.on_request(function(_req)
	return "pong"
end)
