-- A6 vendored-native example: a sealed app that makes one HTTP GET through its own `hyper` library.
--
-- `hyper` is not built in. It is the native library this app's `.app.ntar` carries at native/hyper.so, reached through the
-- app-local alias `@hyper` (.luaurc), and it loads only where an operator granted the app `hyper`.
-- The operator also gives the app two URLs as secrets (`HYPER_FIXTURE_URL`, `HYPER_DEAD_URL`), so nothing about the
-- target is in the sealed bytes.
local http = require("@neocloud/http")
local env = require("@neocloud/env")

-- Required on the first use, not as the app loads: an app that was not granted `hyper` still loads and serves
-- /health, and what fails is the call that needs the library.
local function load_hyper()
	local ok, found = pcall(require, "@hyper")
	if ok then
		return found, nil
	end
	return nil, tostring(found)
end

http.on_request(function(req)
	local path = req.path
	if path == "/health" then
		return http.response(200, "ok")
	elseif path == "/config" then
		return http.response(200, {
			fixture = env.get("HYPER_FIXTURE_URL") ~= nil,
			dead = env.get("HYPER_DEAD_URL") ~= nil,
		})
	elseif path == "/fetch" then
		local run = req:param("run") or "run"
		local which = req:param("which") or "fixture"
		local base = env.get(which == "dead" and "HYPER_DEAD_URL" or "HYPER_FIXTURE_URL")
		if base == nil then
			return http.response(409, { error = "the operator has not set the URL" })
		end
		local hyper, why = load_hyper()
		if hyper == nil then
			return http.response(403, { denied = true, error = why })
		end
		local resp, err = hyper.get(base .. "/probe/" .. run, {
			timeout = 5,
			follow_redirects = false,
			headers = { ["x-a6-run"] = run },
		})
		if resp == nil then
			return http.response(502, { error = true, kind = err.kind, message = err.message })
		end
		return http.response(200, {
			status = resp.status,
			body = resp.body,
			url = resp.url,
			fixture = resp.headers["x-a6-fixture"],
		})
	end
	return http.response(404, "no such route")
end)
