-- Processes: the processes and machine of the node's host, through the operator's loopback provider.
-- Every route but health needs the application access code; endings need an explicit confirmation and name the exact
-- process by its identity (boot, PID and start time), which the provider checks again before it signals anything.
local Auth = require("auth")
local Provider = require("provider")
local Relay = require("relay")
local http = require("neocloud:http")

-- Show up on the NeoCloud desktop (flying-dice/neocloud-apps owns the shared `registry` namespace and this app
-- allowlists its URI in neocloud.json). The entry updates whenever the app loads.
pcall(function()
	require("kv://apps/registry"):put("processes", {
		title = "Processes", url = "/apps/processes/", icon = "speedometer", color = "#3a7d44",
		description = "Processes and resource use of this machine.",
	})
end)

local CODE = "process-provider-unavailable"

local function ask(method: string, path: string)
	local status, doc = Provider.call(method, path)
	return Relay.answer(CODE, status, doc)
end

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
	if req.method == "GET" and req.path == "/api/processes" then
		return ask("GET", "/v1/processes")
	end
	if req.method == "GET" and req.path == "/api/machine" then
		return ask("GET", "/v1/machine")
	end
	local id, how = req.path:match("^/api/processes/([^/]+)/(terminate)$")
	if not id then
		id, how = req.path:match("^/api/processes/([^/]+)/(force%-terminate)$")
	end
	if req.method == "POST" and id then
		if #id > 64 or not id:match("^%x+%-%d+%-%d+$") then
			return Auth.failure(422, "That is not a process identity.", "bad-identity")
		end
		local body, failure = Auth.body(req)
		if not body then
			return failure
		end
		if body:get("confirm") ~= true then
			return Auth.failure(422, "Confirm the ending: send {\"confirm\": true}.", "confirm-required")
		end
		return ask("POST", "/v1/processes/" .. id .. (how == "terminate" and "/terminate" or "/kill"))
	end
	return http.response(404, { error = "Not found." })
end)
