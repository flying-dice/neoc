--!nocheck
-- Story 011: Start with no modules and grant what an app needs.

local helpers = require("./helpers")
local proc = require("../harness/proc")

local STORY = { "neocloud", "011" }
local HTTP, routed = helpers.HTTP, helpers.routed

local TRY = [[
local http = require("neocloud:http")
http.on_request(function(req)
  local ok, err = pcall(require, req.query and req.query.module or req.path:sub(2))
  return { ok = ok, err = tostring(err) }
end)
]]

--- `HTTP + extra`.
local function http_plus(...: string): { string }
	local out = table.clone(HTTP)
	for _, m in { ... } do
		table.insert(out, m)
	end
	return out
end

--- `urllib.parse.quote(text, safe="")`.
local function quote(text: string): string
	return (string.gsub(text, "[^%w_%.%-~]", function(c)
		return string.format("%%%02X", string.byte(c))
	end))
end

local function try_require(n: any, app: string, module: string): any
	local r = n:app(app, "/" .. module)
	assert(r.status == 200, tostring(r))
	return r.data
end

return function(spec)
	spec.test("an app with no grants runs pure Luau and nothing else", { story = STORY, ac = 1 }, function(t)
		-- An app with no grants can run pure Luau and nothing else: `require` of any `neocloud:` or `@neoc/` module fails with a
		-- message saying to declare it in `apis` and grant it.
		local node = t.node()
		local app = node:unique("bare")
		local r = node:post(`/api/apps/{app}/deployments`, { files = { ["main.luau"] = TRY }, grant = HTTP })
		spec.eq(r.status, 201, r)
		local offered = {}
		for _, o in node:grants(app).offered do
			if o.module ~= "neocloud:http" then
				table.insert(offered, o.module)
			end
		end
		spec.ok(#offered > 30, #offered)
		for _, module in offered do
			local got = try_require(node, app, module)
			spec.eq(got.ok, false, module)
			spec.ok(
				spec.contains(got.err, `isn't granted to {app}`) and spec.contains(got.err, 'neocloud.json "apis"') and spec.contains(got.err, "grant it"),
				module .. " " .. spec.show(got)
			)
		end
		-- and pure Luau needs nothing
		local p = node:unique("pure")
		spec.eq(
			node:post(`/api/apps/{p}/deployments`, {
				files = { ["main.luau"] = 'require("neocloud:http").on_request(function() return tostring(20 + 22) end)' },
				grant = HTTP,
			}).status,
			201
		)
		spec.eq(node:app(p).text, "42")
	end)

	spec.test("a granted module works and a declared but ungranted one stays pending", { story = STORY, ac = 2 }, function(t)
		-- An app can use a module when it is granted. A module it declares but is not granted stays pending and its `require` fails.
		local node = t.node()
		local app = node:unique("pend")
		local r = node:post(`/api/apps/{app}/deployments`, {
			files = { ["main.luau"] = TRY },
			apis = http_plus("@neoc/json", "@neoc/time"),
			grant = http_plus("@neoc/json"),
		})
		spec.ok(r.status == 201 and helpers.same(r.data.granted, http_plus("@neoc/json")) and spec.same(r.data.pending, { "@neoc/time" }), r.data)
		spec.eq(try_require(node, app, "@neoc/json").ok, true)
		local pending = try_require(node, app, "@neoc/time")
		spec.ok(pending.ok == false and spec.contains(pending.err, "isn't granted"), pending)
		local g = node:grants(app)
		spec.ok(spec.same(g.pending, { "@neoc/time" }) and table.find(g.declared, "@neoc/time") ~= nil, g)
	end)

	spec.test("a grant belongs to the app and stays across revisions", { story = STORY, ac = 3 }, function(t)
		-- A grant belongs to the app and stays across revisions.
		local node = t.node()
		local app = node:unique("stay")
		node:deploy(app, { ["main.luau"] = TRY }, { apis = http_plus("@neoc/json") })
		node:deploy(app, { ["main.luau"] = TRY .. "\n-- second" }, { apis = HTTP })
		node:deploy(app, { ["main.luau"] = TRY .. "\n-- third" }, { apis = HTTP, grant = false })
		spec.has(node:grants(app).granted, "@neoc/json")
		spec.eq(try_require(node, app, "@neoc/json").ok, true)
	end)

	for _, group in { "*", "neocloud:*", "@neoc", "all", "@neoc/*" } do
		spec.test(`a grant is for one module, not a group or everything [{group}]`, { story = STORY, ac = 4 }, function(t)
			-- A grant is for one module; there is no grant for a group of modules or for everything.
			local node = t.node()
			local app = node:unique("single")
			node:deploy(app, { ["main.luau"] = TRY }, { apis = HTTP })
			local r = node:post(`/api/apps/{app}/grants`, { modules = { group } })
			spec.eq(r.status, 400, r)
			r = node:post(`/api/apps/{app}/grants/{group}`)
			spec.ok(r.status == 400 or r.status == 404, r)
			spec.eq(node:grants(app).granted, HTTP)
		end)
	end

	spec.test("revoking a grant stops the next require on every node within a second", { story = STORY, ac = 5 }, function(t)
		-- Revoking a grant stops the next `require` on every node within 1 second.
		local node, node_b = t.node(), t.node_b()
		local app = node:unique("revoke")
		node:deploy(app, { ["main.luau"] = TRY }, { apis = http_plus("@neoc/time") })
		for _, n in { node, node_b } do
			spec.eq(n:wait_app(app, function(r)
				return r.status == 200
			end, "/@neoc/time").data.ok, true)
		end
		spec.eq(node:delete(`/api/apps/{app}/grants/%40neoc%2Ftime`).status, 200)
		local began = proc.clock()
		for _, n in { node, node_b } do
			spec.ok(
				helpers.until_(function()
					return n:app(app, "/@neoc/time").data.ok == false
				end, 3, 0.05),
				n.name .. " still allows it"
			)
		end
		spec.ok(proc.clock() - began <= 1.0, proc.clock() - began)
	end)

	spec.test("handles need no grant but building documents with json does", { story = STORY, ac = 6 }, function(t)
		-- Values the platform hands an app (requests, KV values ... as `@neoc/json` handles) need no grant; only `require` is
		-- gated, so building documents with `require("@neoc/json")` still needs that grant.
		local node = t.node()
		local app = node:unique("handles")
		local code = routed(
			[[
      if req.path == "/body" then return tostring(req:json():get("n")) end
      if req.path == "/kv" then require("neocloud:kv").put("k", { v = 5 }) return tostring(require("neocloud:kv").get("k"):get("v")) end
      if req.path == "/build" then local ok, err = pcall(require, "@neoc/json") return tostring(ok) end]],
			"local _ = 0"
		)
		spec.eq(node:post(`/api/apps/{app}/deployments`, { files = { ["main.luau"] = code }, grant = http_plus("neocloud:kv") }).status, 201)
		spec.eq(node:app(app, "/body", { method = "POST", json = { n = 7 } }).text, "7")
		spec.eq(node:app(app, "/kv").text, "5")
		spec.eq(node:app(app, "/build").data, "false")
	end)

	spec.test("every grant, revoke and acceptance is logged with who made it", { story = STORY, ac = 7 }, function(t)
		-- Every grant, revoke and acceptance is logged for the app with who or what made it (`mcp`, `console`, `cli`, `dev`,
		-- `install`).
		local node = t.node()
		local app = node:unique("who")
		node:deploy(app, { ["main.luau"] = TRY }, { apis = HTTP })
		node:post(`/api/apps/{app}/grants/%40neoc%2Fjson?by=cli`)
		node:delete(`/api/apps/{app}/grants/%40neoc%2Fjson?by=dev`)
		node:post(`/api/apps/{app}/grants/%40neoc%2Fcsv`)
		node:mcp("grant_module", { app = app, module = "@neoc/time" })
		node:mcp("revoke_module", { app = app, module = "@neoc/time" })
		for _, pattern in {
			"cli added to the grants: @neoc/json",
			"dev revoked @neoc/json",
			"console added to the grants: @neoc/csv",
			"mcp added to the grants: @neoc/time",
			"mcp revoked @neoc/time",
		} do
			spec.ok(node:wait_log(app, pattern), pattern .. "\n" .. node:log_text(app))
		end
		local by: { [string]: string } = {}
		for _, e in node:history(app) do
			by[`{e.module}|{e.action}`] = e.by
		end
		spec.ok(by["@neoc/json|granted"] == "cli" and by["@neoc/json|revoked"] == "dev", by)
		spec.eq(by["@neoc/csv|granted"], "console")
		spec.ok(by["@neoc/time|granted"] == "mcp" and by["@neoc/time|revoked"] == "mcp", by)
	end)

	spec.test("apps are never offered the host", { story = STORY, ac = 8 }, function(t)
		-- Apps are never offered the filesystem, processes, raw sockets, the host environment, Docker, the keyring or raw
		-- database drivers.
		local node = t.node()
		local app = node:unique("host")
		node:deploy(app, { ["main.luau"] = TRY }, { apis = HTTP })
		local offered: { [string]: boolean } = {}
		local count = 0
		for _, o in node:grants(app).offered do
			if not offered[o.module] then
				count += 1
			end
			offered[o.module] = true
		end
		for _, banned in { "@neoc/fs", "@neoc/process", "@neoc/net", "@neoc/env", "@neoc/os", "@neoc/socket", "@neoc/compile" } do
			spec.ok(not offered[banned], banned)
			local r = node:post(`/api/apps/{app}/grants/{quote(banned)}`)
			spec.eq(r.status, 400, banned .. " " .. tostring(r))
		end
		spec.ok(offered["neocloud:http"] and count >= 39, count)
	end)

	spec.test("a module NeoCloud never offers cannot be declared, granted or required", { story = STORY, ac = 9 }, function(t)
		-- A module NeoCloud never offers (`@neoc/compile`, `@neoc/fs`) cannot be declared, granted or required: it is refused
		-- naming the module.
		local node = t.node()
		local app = node:unique("never")
		local r = node:deploy(app, { ["main.luau"] = TRY }, { apis = http_plus("@neoc/compile", "@neoc/fs") })
		spec.ok(r.status == 400 and spec.contains(r.error, "`@neoc/compile`") and spec.contains(r.error, "`@neoc/fs`"), r)
		node:deploy(app, { ["main.luau"] = TRY }, { apis = HTTP })
		local g = node:post(`/api/apps/{app}/grants/%40neoc%2Fcompile`)
		spec.ok(g.status == 400 and spec.contains(g.error, "`@neoc/compile`"), g)
		for _, module in { "@neoc/compile", "@neoc/fs" } do
			local got = try_require(node, app, module)
			spec.ok(got.ok == false and spec.contains(got.err, module), got)
		end
		local err = spec.raises(function()
			node:mcp("grant_module", { app = app, module = "@neoc/compile" })
		end)
		spec.has(err, "@neoc/compile")
	end)
end
