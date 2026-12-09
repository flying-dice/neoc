-- The one door to the host: an operator-configured provider on this machine's loopback, reached with @neoc/http.
--
-- The operator sets two secrets: PROVIDER_URL, exactly `http://127.0.0.1:<port>`, and PROVIDER_TOKEN, the provider's
-- bearer. This app refuses any other address before it sends anything, sends only the fixed `/v1/...` routes written in
-- the app and never a path, method or body taken from a request, and forwards no caller credential. The `@neoc/http`
-- grant itself is not host-scoped (NeoCloud has no egress policy yet), so this loopback rule is the app's, in code.
local env = require("neocloud:env")
local client = require("@neoc/http")

local Provider = {}

local function config()
	local base, token = env.get("PROVIDER_URL"), env.get("PROVIDER_TOKEN")
	if type(base) ~= "string" or type(token) ~= "string" then
		return nil, "No host provider is configured on this node."
	end
	local port = base:match("^http://127%.0%.0%.1:(%d+)$")
	if not port or tonumber(port) < 1 or tonumber(port) > 65535 then
		return nil, "The configured host provider is not on this machine's loopback."
	end
	if #token ~= 64 or not token:match("^%x+$") then
		return nil, "The configured host provider credential is malformed."
	end
	return { base = base, token = token }
end

-- `status, document` from the provider (the document is one @neoc/json handle), or `nil, reason` when there is no
-- provider to ask: not configured, not loopback, or not answering.
function Provider.call(method: string, path: string, options: { window: string?, body: string? }?)
	local cfg, why = config()
	if not cfg then
		return nil, why
	end
	local headers = { authorization = "Bearer " .. cfg.token }
	local body = nil
	if options and options.window then
		headers["x-window"] = options.window
	end
	if options and options.body then
		headers["content-type"] = "application/json"
		body = options.body
	end
	local res = client.fetch(cfg.base .. path, {
		method = method,
		headers = headers,
		body = body,
		timeout = 6,
		connect_timeout = 2,
		follow_redirects = false,
		max_body = 262144,
	})
	if not res then
		return nil, "The host provider is not answering."
	end
	local doc = res:json()
	return res.status, doc
end

return Provider
