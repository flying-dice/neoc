--!nocheck
-- Story 035: Reach an app by path or by its own host name.

local helpers = require("./helpers")

local STORY = { "neocloud", "035" }
local HTTP, echo_app, routed = helpers.HTTP, helpers.echo_app, helpers.routed

local KINDS = routed(
	[[
  local p = req.path
  if p == "/text" then return "plain text" end
  if p == "/json" then return json.object():set("a", 1) or nil end
  if p == "/handle" then local o = json.object() o:set("a", 1) return o end
  if p == "/response" then return http.response(201, "made", { ["x-extra"] = "yes" }) end
  if p == "/table" then return { ok = true, list = { 1, 2 } } end
  if p == "/nothing" then return nil end
  if p == "/number" then return 42 end
  if p == "/function" then return function() end end
  if p == "/raise" then error("handler exploded") end
  return http.response(404, "not found")]],
	'local json = require("@neoc/json")'
)
-- routed() turns "nothing" into a 404, so the 204 case needs a handler of its own
local NOTHING = 'require("neocloud:http").on_request(function(req) return nil end)\n'
local NO_HANDLER = 'local http = require("neocloud:http")\nlocal x = 1\n'
local APIS = { "neocloud:http", "@neoc/json" }

-- the module-scoped `app` fixture: deployed once on the limits node, on first use
local appName: string? = nil
local function app(t: any): string
	if appName == nil then
		local limits_node = t.limits_node()
		local name = limits_node:unique("route")
		local files = {
			["main.luau"] = KINDS,
			["public/index.html"] = "<h1>home</h1>",
			["public/style.css"] = "body{}",
			["public/data.json"] = "{}",
			["public/logo.svg"] = "<svg/>",
			["public/app.js"] = "1",
			["public/notes.txt"] = "txt",
			["public/sub/page.html"] = "<p>sub</p>",
		}
		local r = limits_node:deploy(name, files, { apis = APIS })
		assert(r.status == 201, tostring(r))
		appName = name
	end
	return appName :: string
end

return function(spec)
	spec.test("path and host routes reach the live revision and a stored one", { story = STORY, ac = 1 }, function(t)
		-- `/apps/<app>/…` and `<app>.<domain>/…` reach the live revision; `/apps/<app>@<revision>/…` and
		-- `<revision>.<app>.<domain>/…` reach one stored revision (the app domain is `spec.test` on this node).
		local n = t.limits_node()
		local name = app(t)
		local old = n:get("/api/apps").data.apps[name]
		n:deploy(name, { ["main.luau"] = echo_app("newer") }, { apis = HTTP })
		local ok, err = pcall(function()
			spec.ok(
				n:wait_app(name, function(r)
					return r.text == "newer"
				end) ~= nil
			)
			spec.eq(n:request("GET", "/", { token = false, headers = { host = `{name}.spec.test` } }).text, "newer")
			spec.eq(n:request("GET", "/", { token = false, headers = { host = `{name}.spec.test:8080` } }).text, "newer")
			spec.eq(n:app(`{name}@{old}`, "/text").text, "plain text")
			spec.eq(n:request("GET", "/text", { token = false, headers = { host = `{old}.{name}.spec.test` } }).text, "plain text")
		end)
		n:post(`/api/apps/{name}/rollback`, { revision = old })
		n:wait_app(name, function(r)
			return r.status == 200
		end, "/text")
		if not ok then
			error(err, 0)
		end
	end)

	spec.test("public files are served before the handler and slash serves index html", { story = STORY, ac = 2 }, function(t)
		-- A GET or HEAD for a file under the app's `public/` folder is answered from the revision before the app's handler
		-- runs; `/` serves `public/index.html`.
		local n = t.limits_node()
		local name = app(t)
		local root = n:app(name, "/")
		spec.ok(root.text == "<h1>home</h1>" and spec.startswith(root.headers["content-type"], "text/html"), root)
		spec.eq(n:app(name, "/sub/page.html").text, "<p>sub</p>")
		for _, case in {
			{ "/style.css", "text/css" },
			{ "/data.json", "application/json" },
			{ "/logo.svg", "image/svg+xml" },
			{ "/app.js", "javascript" },
			{ "/notes.txt", "text/plain" },
		} do
			local path, ctype = case[1], case[2]
			local r = n:app(name, path)
			spec.ok(r.status == 200 and spec.contains(r.headers["content-type"] or "", ctype), path .. " " .. spec.show(r.headers))
		end
		local head = n:app(name, "/style.css", { method = "HEAD" })
		spec.ok(head.status == 200 and head.text == "", head)
		spec.ne(n:app(name, "/style.css", { method = "POST" }).text, "body{}", "only GET and HEAD are served from public/")
	end)

	spec.test("every answer carries the node and revision headers", { story = STORY, ac = 3 }, function(t)
		-- Every answer from an app carries `x-neocloud-node` and `x-neocloud-revision`.
		local limits_node = t.limits_node()
		local name = app(t)
		local rev = limits_node:get("/api/apps").data.apps[name]
		for _, path in { "/text", "/style.css", "/raise", "/nothing-here", "/" } do
			local r = limits_node:app(name, path)
			spec.ok(r.headers["x-neocloud-node"] == "spec-limits" and r.headers["x-neocloud-revision"] == rev, path .. " " .. spec.show(r.headers))
		end
	end)

	spec.test("a handler may answer with text a handle a response a table or nothing", { story = STORY, ac = 4 }, function(t)
		-- A handler may answer with text (200), a JSON handle (200, JSON), `http.response(status, body, headers)`, a plain
		-- table of plain values (200, JSON) or nothing (204); anything else is a 500 that says what is allowed.
		local n = t.limits_node()
		local name = app(t)
		local tx = n:app(name, "/text")
		spec.ok(tx.status == 200 and tx.text == "plain text", tx)
		local h = n:app(name, "/handle")
		spec.ok(h.status == 200 and spec.startswith(h.headers["content-type"], "application/json") and spec.same(h.data, { a = 1 }), h)
		local r = n:app(name, "/response")
		spec.ok(r.status == 201 and r.text == "made" and r.headers["x-extra"] == "yes", r)
		local tb = n:app(name, "/table")
		spec.ok(
			tb.status == 200 and spec.startswith(tb.headers["content-type"], "application/json") and spec.same(tb.data, { ok = true, list = { 1, 2 } }),
			tb
		)
		for _, bad in { "/number", "/function" } do
			local e = n:app(name, bad)
			spec.ok(e.status == 500 and spec.contains(e.error, "http handler returns a string, a @neoc/json handle, an http.response(...) or nil"), bad .. " " .. tostring(e))
		end
		local none = n:unique("nothing")
		n:deploy(none, { ["main.luau"] = NOTHING }, { apis = HTTP })
		local nr = n:wait_app(none, function(x)
			return x.status == 204
		end)
		spec.ok(nr ~= nil and nr.text == "", n:app(none))
	end)

	spec.test("no handler 501 a raising handler 500 and an unloadable app 502", { story = STORY, ac = 5 }, function(t)
		-- An app with no HTTP handler answers 501 `the app registered no http handler`, a handler that raises answers 500
		-- with the error, and an app a node cannot load answers 502.
		local n = t.limits_node()
		local name = app(t)
		local quiet = n:unique("quiet")
		n:deploy(quiet, { ["main.luau"] = NO_HANDLER }, { apis = HTTP })
		local r = n:wait_app(quiet, function(x)
			return x.status == 501
		end)
		spec.ok(r ~= nil and spec.contains(r.error, "the app registered no http handler"), n:app(quiet))
		local raised = n:app(name, "/raise")
		spec.ok(raised.status == 500 and spec.contains(raised.error, "handler exploded"), raised)
		local broken = n:unique("broken")
		n:deploy(broken, { ["main.luau"] = "this is not luau (" }, { apis = HTTP })
		spec.ok(n:app(broken).status == 502 and spec.contains(n:app(broken).error, "failed to load"), n:app(broken))
	end)

	spec.test("a request body over 8 mib is refused with 413", { story = STORY, ac = 6 }, function(t)
		-- A request body over 8 MiB is refused with 413.
		local limits_node = t.limits_node()
		local name = app(t)
		spec.eq(limits_node:app(name, "/text", { method = "POST", data = string.rep("x", 9 * 1024 * 1024) }).status, 413)
	end)

	spec.test("unknown apps revisions and hosts answer 404 and slash redirects to the console", { story = STORY, ac = 7 }, function(t)
		-- An unknown app or revision answers 404; a host that is neither an app's nor under the app domain answers 404
		-- (`use /apps/<app>/, <app>.<domain> or /console/`), except `/`, which redirects to the console.
		local n = t.limits_node()
		local name = app(t)
		spec.eq(n:app("no-such-app-anywhere").status, 404)
		spec.eq(n:app(`{name}@0123456789abcdef`).status, 404)
		local other = n:request("GET", "/whatever", { token = false, headers = { host = "elsewhere.example.org" } })
		spec.ok(other.status == 404 and spec.contains(other.error, "/apps/<app>/") and spec.contains(other.error, "/console/"), other)
		local root = n:request("GET", "/", { token = false, headers = { host = "elsewhere.example.org" } })
		local s = root.status
		spec.ok(
			(s == 301 or s == 302 or s == 303 or s == 307 or s == 308)
				and spec.endswith((string.gsub(root.headers["location"] or "", "/+$", "")), "/console"),
			root
		)
		spec.eq(n:request("GET", "/", { token = false, headers = { host = "no-such.spec.test" } }).status, 404)
	end)
end
