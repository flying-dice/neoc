-- Receives telemetry batches from a webhook adapter and keeps the latest one in KV.
local http = require("neocloud:http")
local kv = require("neocloud:kv")
local json = require("lib:json")

http.on_request(function(req)
	if req.method == "POST" and req.path == "/ingest" then
		local batch = req:json() -- one lib:json array handle
		kv.put("received", (kv.get("received") or 0) + batch:len())
		kv.put("last", batch:get(batch:len()))
		return http.response(204)
	end
	local out = json.object()
	out:set("received", kv.get("received") or 0)
	local last = kv.get("last")
	if last ~= nil then
		out:set("last", last)
	end
	return out
end)
