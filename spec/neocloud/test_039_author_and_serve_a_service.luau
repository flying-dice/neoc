--!nocheck
-- Story 039: Author and serve a service with the app-safe Lute surface (Alpha item A5).

local helpers = require("./helpers")
local proc = require("../harness/proc")
local target = require("../harness/target")

local STORY = { "neocloud", "039" }
local ABC_SHA256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"

--- Every other native module of Lute, linked into each node and offered to no app.
local OTHER_LUTE = {
	"@lute/process",
	"@lute/fs",
	"@lute/net",
	"@lute/net/client",
	"@lute/net/server",
	"@lute/vm",
	"@lute/luau",
	"@lute/io",
	"@lute/task",
	"@lute/time",
	"@lute/system",
}

--- Hash `abc` with Lute, encode it with neoc, answer through NeoCloud. The modules load when the request comes, so an
--- app without one of them still loads and the request is what fails.
local LAZY_HASH = [[
local http = require("@neocloud/http")
http.on_request(function(req)
  local crypto = require("@lute/crypto")
  local hex = require("@neoc/hex")
  return http.response(200, hex.encode(crypto.digest(crypto.hash.sha256, "abc")))
end)
]]

--- The same, with every module required as the app loads.
local EAGER_HASH = [[
local crypto = require("@lute/crypto")
local hex = require("@neoc/hex")
local http = require("@neocloud/http")
http.on_request(function(req)
  return http.response(200, hex.encode(crypto.digest(crypto.hash.sha256, "abc")))
end)
]]

local HASH_APIS = { "@lute/crypto", "@neoc/hex", "@neocloud/http" }

local TRY = [[
local http = require("@neocloud/http")
http.on_request(function(req)
  local ok, err = pcall(require, req.path:sub(2))
  return { ok = ok, err = tostring(err) }
end)
]]

local SHAPE = [[
local http = require("neocloud:http")
local crypto = require("@lute/crypto")
http.on_request(function(req)
  return {
    digest = type(crypto.digest),
    hash = type(crypto.hash),
    secretbox = type(crypto.secretbox),
    password = type(crypto.password),
    frozen = table.isfrozen(crypto),
    same = crypto == require("@LUTE/crypto"),
  }
end)
]]

local function quote(text: string): string
	return (string.gsub(text, "[^%w_%.%-~]", function(c)
		return string.format("%%%02X", string.byte(c))
	end))
end

local function init(binary: string, cwd: string, ...: string)
	local argv = { binary, "init" }
	for _, a in { ... } do
		table.insert(argv, a)
	end
	return proc.run(argv, { cwd = cwd, env = helpers.clean_env({ HOME = cwd }) })
end

--- A log message containing `text` as it is (app names have hyphens, which are Lua pattern characters).
local function containing(text: string): (string) -> boolean
	return function(message)
		return string.find(message, text, 1, true) ~= nil
	end
end

local function active(node: any, app: string): string?
	return node:get("/api/apps").data.apps[app]
end

return function(spec)
	spec.test("a scaffolded app serves its revision and keeps its counter across a restart", { story = STORY, ac = { 1, 2 } }, function(t)
		-- A scaffolded app deployed with `--grant-declared` to a fresh loopback node serves from the revision the deploy named,
		-- and its KV counter continues across a restart of the node on the same revision.
		local node, tmp = t.fresh_node("spec-service"), t:tmp()
		-- where the real service is reachable: always the host's loopback. A node started locally listens there and nowhere
		-- else; a container's node may listen on every interface of its own, published on the host's loopback.
		spec.ok(spec.startswith(node.url, "http://127.0.0.1:"), node.url)
		if not target.isDocker() then
			spec.eq(node.listen_host, "127.0.0.1")
		end
		local app = node:unique("svc")
		spec.eq(init(t.neocloud_bin(), tmp, app, "-t", "hello").code, 0)
		local deployed = node:cli({ "deploy", `{tmp}/{app}`, "--grant-declared" })
		spec.eq(deployed.returncode, 0, deployed.stderr)
		local printed = string.match(deployed.stdout, "is live as (%x+)")
		local named = active(node, app)
		spec.ok(printed ~= nil and named == printed, "the deploy printed " .. tostring(printed) .. ", the node lists " .. tostring(named) .. ": " .. deployed.stdout)
		local root = node:app(app)
		spec.ok(root.status == 200 and root.data.app == app and root.data.revision == named, root)
		spec.eq(node:app(app, "/count").data.hits, 1)
		spec.eq(node:app(app, "/count").data.hits, 2)
		node:restart()
		local after = node:wait_app(app, function(r)
			return r.status == 200
		end, "/", 30)
		spec.ok(after ~= nil and after.data.revision == named, after)
		spec.eq(active(node, app), named)
		spec.eq(node:app(app, "/count").data.hits, 3)
	end)

	spec.test("an app hashes abc with Lute, encodes it with neoc and answers through NeoCloud", { story = STORY, ac = 3 }, function(t)
		-- An app granted `@lute/crypto`, `@neoc/hex` and `@neocloud/http` answers an HTTP request for the SHA-256 of `abc`,
		-- hex-encoded, with the pinned digest.
		local node = t.node()
		for _, source in { EAGER_HASH, LAZY_HASH } do
			local app = node:unique("sha")
			local r = node:deploy(app, { ["main.luau"] = source }, { apis = HASH_APIS })
			spec.ok(r.status == 201 and #r.data.pending == 0, r)
			local served = node:app(app)
			spec.ok(served.status == 200 and served.text == ABC_SHA256, served)
		end
	end)

	spec.test("withholding a required grant stops the answer and the log says how to grant it", { story = STORY, ac = 4 }, function(t)
		-- The same app with `@lute/crypto` withheld does not answer with a digest and says so; with `@neocloud/http` withheld it
		-- does not load. Granting the module restores the answer.
		local node = t.node()
		local app = node:unique("withheld")
		local r = node:deploy(app, { ["main.luau"] = LAZY_HASH }, { apis = HASH_APIS, grant = false })
		spec.eq(r.status, 201, r)
		spec.eq(node:post(`/api/apps/{app}/grants`, { modules = { "@neocloud/http", "@neoc/hex" } }).status, 200)
		local served = node:app(app)
		spec.ok(served.status >= 500 and not spec.contains(served.text, ABC_SHA256), served)
		local logged = node:wait_log(app, containing("@lute/crypto isn't granted to " .. app), 10)
		spec.ok(logged ~= nil and spec.contains(logged, "grant it"), node:log_text(app))
		spec.eq(node:post(`/api/apps/{app}/grants/{quote("@lute/crypto")}`).status, 200)
		local restored = node:wait_app(app, function(x)
			return x.status == 200
		end, "/", 15)
		spec.ok(restored ~= nil and restored.text == ABC_SHA256, node:app(app))

		local bare = node:unique("nohttp")
		spec.eq(node:deploy(bare, { ["main.luau"] = EAGER_HASH }, { apis = HASH_APIS, grant = false }).status, 201)
		spec.eq(node:post(`/api/apps/{bare}/grants`, { modules = { "@lute/crypto", "@neoc/hex" } }).status, 200)
		local down = node:app(bare)
		spec.ok(down.status >= 500 and not spec.contains(down.text, ABC_SHA256), down)
		spec.ok(node:wait_log(bare, containing("@neocloud/http isn't granted to " .. bare), 10) ~= nil, node:log_text(bare))
		spec.eq(node:post(`/api/apps/{bare}/grants/{quote("@neocloud/http")}`).status, 200)
		local back = node:wait_app(bare, function(x)
			return x.status == 200
		end, "/", 15)
		spec.ok(back ~= nil and back.text == ABC_SHA256, node:app(bare))
	end)

	spec.test("@neocloud/<name> and neocloud:<name> are one module", { story = STORY, ac = 5 }, function(t)
		-- A grant, a declaration or a `require` by either name counts for both; a module named both ways is listed twice.
		local node = t.node()
		local app = node:unique("alias")
		local source = [[
local a = require("@neocloud/http")
local b = require("neocloud:http")
local c = require("@NeoCloud/http")
a.on_request(function() return tostring(a == b and b == c) end)
]]
		-- granted under one name, declared under the other: nothing pending, and both spellings load
		spec.eq(node:deploy(app, { ["main.luau"] = source }, { apis = { "neocloud:http" } }).status, 201)
		local r = node:deploy(app, { ["main.luau"] = source .. "\n-- again" }, { apis = { "@neocloud/http" }, grant = false })
		spec.ok(r.status == 201 and #r.data.pending == 0, r)
		spec.eq(node:grants(app).granted, { "neocloud:http" })
		spec.eq(node:app(app).text, "true")
		-- revoked under the new name, the old one goes too
		spec.eq(node:delete(`/api/apps/{app}/grants/{quote("@neocloud/http")}`).status, 200)
		spec.eq(node:grants(app).granted, {})
		-- a node refreshes its VMs a moment after the control response: poll, for at most 3 s (story 011 expects 1 s), until
		-- the app is refused for this grant, not merely until it stops answering 200
		local denied = helpers.until_(function()
			local r = node:app(app)
			return if r.status ~= 200 and spec.contains(r.text, "isn't granted to " .. app) then r else nil
		end, 3, 0.05)
		spec.ok(denied, "the app was not refused as ungranted after its grant was revoked: " .. tostring(node:app(app)))
		-- granted under the new name, held under the one name
		spec.eq(node:post(`/api/apps/{app}/grants`, { modules = { "@neocloud/http" } }).status, 200)
		spec.eq(node:grants(app).granted, { "neocloud:http" })
		spec.eq(node:wait_app(app, function(x)
			return x.status == 200
		end).text, "true")
		-- both spellings in one declaration is a duplicate
		local both = node:deploy(node:unique("both"), nil, { apis = { "neocloud:http", "@neocloud/http" } })
		spec.ok(both.status == 400 and spec.contains(both.error, "listed twice"), both)
		-- a deploy may name the module to grant either way
		local named = node:unique("grant")
		local g = node:deploy(named, nil, { apis = { "@neocloud/http" }, grant = false })
		spec.eq(g.status, 201, g)
		spec.eq(node:post(`/api/apps/{named}/deployments`, { files = { ["main.luau"] = source }, grant = { "@neocloud/http" } }).status, 201)
		spec.eq(node:grants(named).granted, { "neocloud:http" })
	end)

	spec.test("an app granted Lute's crypto is offered its digests and nothing else of it", { story = STORY, ac = 6 }, function(t)
		-- `digest` and `hash` only: no `secretbox` and no `password`, so no call hashes a password at Lute's 1 GiB cost.
		local node = t.node()
		local app = node:unique("shape")
		local r = node:deploy(app, { ["main.luau"] = SHAPE }, { apis = { "neocloud:http", "@lute/crypto" } })
		spec.eq(r.status, 201, r)
		local got = node:app(app)
		spec.ok(got.status == 200, got)
		spec.eq(got.data, { digest = "function", hash = "table", secretbox = "nil", password = "nil", frozen = true, same = true })
		local view = node:grants(app)
		local offered
		for _, o in view.offered do
			if o.module == "@lute/crypto" then
				offered = o
			end
		end
		spec.ok(offered ~= nil and offered.kind == "lute" and offered.summary ~= "", view.offered)
	end)

	spec.test("no other Lute module is offered, even to an app granted everything offered", { story = STORY, ac = 7 }, function(t)
		-- Declaring or granting one is refused naming it, and `require` of one fails.
		local node = t.node()
		local app = node:unique("lute")
		spec.eq(node:deploy(app, { ["main.luau"] = TRY }, { apis = { "neocloud:http" } }).status, 201)
		-- grant the app every module the node itself lists as offered, not a roster written here
		local roster = {}
		for _, o in node:grants(app).offered do
			table.insert(roster, o.module)
		end
		spec.ok(#roster >= 40 and table.find(roster, "@lute/crypto") ~= nil, roster)
		local all = node:put(`/api/apps/{app}/grants`, { modules = roster })
		spec.eq(all.status, 200, all)
		spec.eq(#node:grants(app).granted, #roster)
		for _, module in OTHER_LUTE do
			local declared = node:deploy(node:unique("decl"), nil, { apis = { "neocloud:http", module } })
			spec.ok(declared.status == 400 and spec.contains(declared.error, "`" .. module .. "`"), module .. " " .. tostring(declared))
			local granted = node:post(`/api/apps/{app}/grants/{quote(module)}`)
			spec.ok(granted.status == 400 and spec.contains(granted.error, module), module .. " " .. tostring(granted))
			local tried = node:app(app, "/" .. module)
			spec.ok(tried.status == 200 and tried.data.ok == false, module .. " " .. tostring(tried))
		end
		spec.ok(not table.find(node:grants(app).granted, "@lute/process"), node:grants(app))
		-- the app really holds the modules it is granted: Lute's digests load for it
		local crypto = node:app(app, "/@lute/crypto")
		spec.ok(crypto.status == 200 and crypto.data.ok == true, crypto)
		-- nor does a different spelling of Lute's crypto give the whole module
		for _, spelling in { "@lute/crypto/", "@lute//crypto", "@lute/crypto/init" } do
			local tried = node:app(app, "/" .. spelling)
			spec.ok(tried.status == 200 and tried.data.ok == false, spelling .. " " .. tostring(tried))
		end
	end)

	spec.test("a module written with its scope in another case needs the same grant", { story = STORY, ac = 9 }, function(t)
		-- `@LUTE/crypto` is `@lute/crypto`: no spelling is served without the grant, one grant covers all, and a manifest
		-- reads every spelling as the one module.
		local node = t.node()
		local app = node:unique("case")
		local spellings = { "@LUTE/crypto", "@Lute/crypto", "@lUtE/crypto", "@lute/crypto" }
		spec.eq(node:deploy(app, { ["main.luau"] = TRY }, { apis = { "neocloud:http" } }).status, 201)
		for _, spelling in spellings do
			local tried = node:app(app, "/" .. spelling)
			spec.ok(tried.status == 200 and tried.data.ok == false, spelling .. " " .. tostring(tried))
			spec.ok(spec.contains(tried.data.err, "isn't granted to " .. app), spelling .. " " .. tostring(tried.data.err))
		end
		for _, spelling in { "@NeoCloud/kv", "@NEOCLOUD/kv", "@NEOC/hex", "@Neoc/hex" } do
			local tried = node:app(app, "/" .. spelling)
			spec.ok(tried.data.ok == false and spec.contains(tried.data.err, "isn't granted to " .. app), spelling .. " " .. tostring(tried.data.err))
		end
		-- one grant, written in any case, is held under the canonical name and covers every spelling
		local g = node:post(`/api/apps/{app}/grants`, { modules = { "@LUTE/crypto", "@NeoCloud/kv", "@NEOC/hex" } })
		spec.eq(g.status, 200, g)
		local held = table.clone(node:grants(app).granted)
		table.sort(held)
		spec.eq(held, { "@lute/crypto", "@neoc/hex", "neocloud:http", "neocloud:kv" })
		for _, spelling in { "@LUTE/crypto", "@Lute/crypto", "@lute/crypto", "@NeoCloud/kv", "@NEOC/hex" } do
			local answered = helpers.until_(function()
				local tried = node:app(app, "/" .. spelling)
				return if tried.status == 200 and tried.data.ok == true then tried else nil
			end, 5, 0.1)
			spec.ok(answered, spelling .. " is not served to an app granted it")
		end
		-- a manifest names it in any case, and revoking it in another takes every spelling away
		local declared = node:deploy(node:unique("decl"), nil, { apis = { "@NEOCLOUD/http", "@LUTE/crypto", "@NEOC/hex" } })
		spec.ok(declared.status == 201 and #declared.data.pending == 0, declared)
		spec.ok(helpers.same(declared.data.granted, { "@lute/crypto", "@neoc/hex", "neocloud:http" }), declared)
		spec.eq(node:delete(`/api/apps/{app}/grants/{quote("@Lute/Crypto")}`).status, 200)
		spec.ok(table.find(node:grants(app).granted, "@lute/crypto") ~= nil, "a different case of the module's own name is another module")
		spec.eq(node:delete(`/api/apps/{app}/grants/{quote("@LUTE/crypto")}`).status, 200)
		spec.ok(table.find(node:grants(app).granted, "@lute/crypto") == nil, node:grants(app))
		-- the node refreshes its VMs a moment after the control response: poll, for at most 3 s, until `require` is refused
		-- as ungranted
		local denied = helpers.until_(function()
			local r = node:app(app, "/@LUTE/crypto")
			return if r.status == 200 and r.data.ok == false and spec.contains(r.data.err, "isn't granted to " .. app) then r else nil
		end, 3, 0.05)
		spec.ok(denied, "@LUTE/crypto was not refused as ungranted after its grant was revoked: " .. tostring(node:app(app, "/@LUTE/crypto")))
	end)

	spec.test("a name under @neocloud/ that is not a platform module is refused", { story = STORY, ac = 8 }, function(t)
		-- At deploy, naming it; and at `require`.
		local node = t.node()
		local refused = node:deploy(node:unique("nope"), nil, { apis = { "neocloud:http", "@neocloud/nope" } })
		spec.ok(refused.status == 400 and spec.contains(refused.error, "`@neocloud/nope`"), refused)
		local app = node:unique("req")
		spec.eq(node:deploy(app, { ["main.luau"] = TRY }, { apis = { "@neocloud/http" } }).status, 201)
		local tried = node:app(app, "/@neocloud/nope")
		spec.ok(tried.status == 200 and tried.data.ok == false, tried)
		spec.ok(spec.contains(tried.data.err, "@neocloud/nope isn't a module NeoCloud provides"), tried)
	end)
end
