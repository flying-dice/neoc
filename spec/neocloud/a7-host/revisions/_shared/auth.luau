-- The app routes sit outside NeoCloud's control API authentication.
-- The operator stores only the SHA-256 digest of a random access code (secret ADMIN_TOKEN_SHA256), never the code.
-- The digest identifies the one human principal this deployment answers to.
local env = require("neocloud:env")
local hash = require("@neoc/hash")
local hex = require("@neoc/hex")
local hmac = require("@neoc/hmac")
local http = require("neocloud:http")

local Auth = {}
local headers = { ["cache-control"] = "no-store" }

function Auth.failure(status, message, code)
	return http.response(status, { error = message, code = code }, headers)
end

function Auth.json(status, payload)
	return http.response(status, payload, headers)
end

-- `true` when the request carries the configured access code; else `false` and the response to send.
function Auth.check(req)
	local digest = env.get("ADMIN_TOKEN_SHA256")
	if type(digest) ~= "string" or #digest ~= 64 or not digest:match("^%x+$") then
		return false, Auth.failure(503, "This deployment is waiting for the operator to configure access.", "access-not-configured")
	end
	local header = req:header("authorization") or ""
	local token = header:match("^Bearer (%x+)$")
	if not token or #token ~= 64 or not hmac.verify(hex.encode(hash.hash("sha256", token)), digest:lower()) then
		return false, Auth.failure(401, "Enter the application access code.", "unauthorized")
	end
	return true
end

-- A stable, non-secret name for the authenticated principal: a prefix of the digest the operator configured.
function Auth.principal()
	return (env.get("ADMIN_TOKEN_SHA256") :: string):lower():sub(1, 16)
end

-- The request's JSON object, or `nil` and the response to send. Small bodies only.
function Auth.body(req)
	if req:length() > 4096 then
		return nil, Auth.failure(413, "The request is too large.", "too-large")
	end
	local ok, payload = pcall(req.json, req)
	if not ok or type(payload) ~= "userdata" then
		return nil, Auth.failure(400, "Use a JSON object.", "bad-body")
	end
	return payload
end

return Auth
