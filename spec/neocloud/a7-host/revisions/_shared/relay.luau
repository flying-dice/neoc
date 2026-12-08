-- Turns what the provider said into this app's answer. Nothing is invented: no provider, no answer.
local http = require("neocloud:http")

local Relay = {}
local headers = { ["cache-control"] = "no-store" }

-- `unavailable_code` is the code the app has always used for "no provider" (`process-provider-unavailable`, ...).
function Relay.answer(unavailable_code: string, status: number?, doc: any)
	if status == nil then
		return http.response(503, { status = "unavailable", code = unavailable_code, error = doc }, headers)
	end
	if status == 200 or status == 201 then
		return http.response(status, doc, headers)
	end
	if status == 503 then
		-- the provider is there but its host has no manager (a service manager that did not boot, for one)
		local reason, from = "The host cannot answer this.", nil
		pcall(function()
			reason = doc:get("manager"):get("reason") or reason
			from = doc:get("error")
		end)
		return http.response(503, { status = "unavailable", code = unavailable_code, error = reason, provider_error = from }, headers)
	end
	if status == 401 then
		return http.response(502, { status = "unavailable", code = "provider-rejected-credentials", error = "The host provider refused this app's credential." }, headers)
	end
	if status == 400 or status == 403 or status == 404 or status == 409 or status == 413 or status == 422 or status == 429 then
		return http.response(status, doc, headers)
	end
	return http.response(502, { status = "unavailable", code = "provider-error", error = "The host provider gave an unexpected answer." }, headers)
end

return Relay
