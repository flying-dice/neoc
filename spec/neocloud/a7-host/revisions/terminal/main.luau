-- Terminal: one human, one window, one session on the operator-selected terminal command, through the operator's
-- loopback provider. There is no route that takes a command, a program or a path: opening a session takes no options, and
-- what runs is the provider's configuration. A session is scoped to the authenticated principal and the window that
-- opened it (`x-window`); another window or principal gets 404.
local Auth = require("auth")
local Provider = require("provider")
local Relay = require("relay")
local http = require("neocloud:http")

-- Show up on the NeoCloud desktop (flying-dice/neocloud-apps owns the shared `registry` namespace and this app
-- allowlists its URI in neocloud.json). The entry updates whenever the app loads.
pcall(function()
	require("kv://apps/registry"):put("terminal", {
		title = "Terminal", url = "/apps/terminal/", icon = "chevron_left_slash_chevron_right", color = "#1c1c1e",
		description = "A terminal session on this machine.",
	})
end)

local CODE = "pty-provider-unavailable"

-- The provider scopes a session by this value: the principal plus the window the person opened.
local function window_of(req)
	local id = req:header("x-window")
	if type(id) ~= "string" or #id < 8 or #id > 48 or not id:match("^[%w%-]+$") then
		return nil
	end
	return Auth.principal() .. ":" .. id
end

local function through(method: string, path: string, window: string, body: string?)
	local status, doc = Provider.call(method, path, { window = window, body = body })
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
	-- availability: asks the provider, so a missing one is a 503 and never an empty success
	if req.method == "GET" and req.path == "/api/session" then
		local status, doc = Provider.call("GET", "/v1/machine")
		if status == 200 then
			return Auth.json(200, { available = true })
		end
		return Relay.answer(CODE, status, doc)
	end
	local window = window_of(req)
	if not window then
		return Auth.failure(400, "Say which window this is (x-window: 8 to 48 letters, digits or hyphens).", "bad-window")
	end
	if req.method == "POST" and req.path == "/api/session" then
		local text = req:text()
		if text ~= "" and text ~= "{}" then
			return Auth.failure(422, "Opening a session takes no options.", "no-options")
		end
		return through("POST", "/v1/sessions", window, "{}")
	end
	local id, op = req.path:match("^/api/session/([%w_%-]+)/(%a+)$")
	if not id then
		id = req.path:match("^/api/session/([%w_%-]+)$")
	end
	if id and #id > 64 then
		return Auth.failure(404, "No such session.", "no-such-session")
	end
	if id and req.method == "GET" and op == "output" then
		local after = tonumber(req:param("after") or "0")
		if not after or after < 0 or after ~= math.floor(after) then
			return Auth.failure(422, "after is a byte offset.", "bad-offset")
		end
		return through("GET", "/v1/sessions/" .. id .. "/output?after=" .. string.format("%d", after), window)
	end
	if id and req.method == "POST" and op == "input" then
		local body, failure = Auth.body(req)
		if not body then
			return failure
		end
		local data = body:get("data")
		if type(data) ~= "string" or #data > 8192 or not data:match("^[A-Za-z0-9+/]*=?=?$") then
			return Auth.failure(422, "data is base64.", "bad-input")
		end
		return through("POST", "/v1/sessions/" .. id .. "/input", window, '{"data":"' .. data .. '"}')
	end
	if id and req.method == "POST" and op == "resize" then
		local body, failure = Auth.body(req)
		if not body then
			return failure
		end
		local rows, cols = body:get("rows"), body:get("cols")
		if type(rows) ~= "number" or type(cols) ~= "number" or rows ~= math.floor(rows) or cols ~= math.floor(cols) then
			return Auth.failure(422, "rows and cols are whole numbers.", "bad-size")
		end
		return through("POST", "/v1/sessions/" .. id .. "/resize", window, string.format('{"rows":%d,"cols":%d}', rows, cols))
	end
	if id and req.method == "DELETE" and op == nil then
		return through("DELETE", "/v1/sessions/" .. id, window)
	end
	return http.response(404, { error = "Not found." })
end)
