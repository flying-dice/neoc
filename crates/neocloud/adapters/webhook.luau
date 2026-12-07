-- A telemetry adapter: POSTs each batch of log records as JSON to `config.url`, with `config.token` (if given) as a
-- bearer token. The batch is a @neoc/json handle and is sent as it is: it never becomes Lua tables.
-- Install with grants for the webhook's host, e.g. { "collector.example.com:443" }.
local adapter = require("neocloud:adapter")

local config = adapter.config()
local url = config:get("url")
assert(type(url) == "string", "config.url is required")
local headers = {}
local token = config:get("token")
if token ~= nil then
	headers.authorization = "Bearer " .. token
end

return {
	export_batch = function(batch)
		local response = adapter.request("POST", url, batch, { headers = headers })
		if response.status >= 300 then
			error("the webhook answered " .. response.status)
		end
	end,
}
