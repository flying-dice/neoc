-- Services: the status of the services the operator approved, through the operator's loopback provider.
-- Read-only here: nothing starts, stops, registers or edits a service, and no agent surface exists.
local Auth = require("auth")
local Provider = require("provider")
local Relay = require("relay")
local http = require("neocloud:http")

-- Show up on the NeoCloud desktop (flying-dice/neocloud-apps owns the shared `registry` namespace and this app
-- allowlists its URI in neocloud.json). The entry updates whenever the app loads.
pcall(function()
	require("kv://apps/registry"):put("services", {
		title = "Services", url = "/apps/services/", icon = "gear_alt", color = "#5b5fc7",
		description = "Status of this machine's approved background services.",
	})
end)

local CODE = "service-provider-unavailable"

http.on_request(function(req)
	if req.method == "GET" and req.path == "/api/health" then
		return { status = "ok" }
	end
	if req.path:sub(1, 5) ~= "/api/" then
		return http.response(404, { error = "Not found." })
	end
	local ok, refusal = Auth.check(req)
	if not ok then
		return refusal
	end
	if req.method == "GET" and req.path == "/api/services" then
		local status, doc = Provider.call("GET", "/v1/services")
		return Relay.answer(CODE, status, doc)
	end
	local unit = req.path:match("^/api/services/([^/]+)$")
	if req.method == "GET" and unit then
		if #unit > 140 or not unit:match("^[%w:_.@%-]+$") then
			return Auth.failure(422, "That is not a service name.", "bad-service")
		end
		local status, doc = Provider.call("GET", "/v1/services/" .. unit)
		return Relay.answer(CODE, status, doc)
	end
	return http.response(404, { error = "Not found." })
end)
