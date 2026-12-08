--!nocheck
-- Story 010: Split an app across files.

local helpers = require("./helpers")

local STORY = { "neocloud", "010" }
local HTTP, routed, manifest = helpers.HTTP, helpers.routed, helpers.manifest

local MAIN = routed(
	[[
  if req.path == "/slug" then return require("lib.slug").make("A B") end
  if req.path == "/pkg" then return require("pkg") end
  if req.path == "/once" then
    require("util"); require("util")
    return tostring(LOADS)
  end
  if req.path == "/cycle" then local ok, err = pcall(require, "ca") return tostring(err) end
  if req.path == "/path" then return package.path end
  if req.path == "/extra" then return require("elsewhere") end
  if req.path == "/changed" then
    package.path = package.path .. ";other/?.luau"
    return require("moved")
  end
  if req.path == "/nested" then return require("sub.a") end
  if req.path == "/ungranted" then
    local ok, err = pcall(require, "needs_kv")
    return tostring(ok) .. ":" .. tostring(err)
  end
  if req.path == "/util" then return require("util").name end]],
	"local _ = 0"
)

local FILES = {
	["main.luau"] = MAIN,
	["util.luau"] = 'LOADS = (LOADS or 0) + 1\nreturn { name = "util" }',
	["lib/slug.luau"] = 'return { make = function(s) return string.lower((string.gsub(s, " ", "-"))) end }',
	["pkg/init.luau"] = 'return "pkg-init"',
	["ca.luau"] = 'return require("cb")',
	["cb.luau"] = 'return require("ca")',
	["extra/elsewhere.luau"] = 'return "extra-found"',
	["other/moved.luau"] = 'return "moved-found"',
	["sub/a.luau"] = 'return require("sub.b")',
	["sub/b.luau"] = 'return "sub-b"',
	["needs_kv.luau"] = 'return require("neocloud:kv")',
}

-- the module-scoped `app` fixture: limits_node has one VM per app, so "once per VM" is observable as "once"
local appNode, appName = nil, nil
local function app(t: any): (any, string)
	if appName == nil then
		local n = t.limits_node()
		local name = n:unique("split")
		local r = n:deploy(name, FILES, { apis = HTTP })
		assert(r.status == 201, tostring(r))
		appNode, appName = n, name
	end
	return appNode, appName :: string
end

return function(spec)
	spec.test("require finds a neighbour file, a dotted path and a folder module", { story = STORY, ac = 1 }, function(t)
		-- `require("util")` finds `util.luau` at the app root, with no setting; a folder with `init.luau` is a module (and
		-- `require("lib.slug")` is `lib/slug.luau`).
		local n, a = app(t)
		spec.eq(n:app(a, "/util").data, "util")
		spec.eq(n:app(a, "/slug").data, "a-b")
		spec.eq(n:app(a, "/pkg").data, "pkg-init")
	end)

	spec.test("a nested file reaches its neighbour by its path from the app root", { story = STORY, ac = 1 }, function(t)
		-- A file in a folder is its dotted path from the root: `sub/a.luau` reaches `sub/b.luau` as `require("sub.b")`.
		local n, a = app(t)
		spec.eq(n:app(a, "/nested").data, "sub-b")
		spec.eq(n:app(a, "/util").data, "util") -- and a root file is found from the root
	end)

	spec.test("a module runs once per VM", { story = STORY, ac = 2 }, function(t)
		-- A module runs once per VM however often it is required.
		local n, a = app(t)
		spec.eq(n:app(a, "/once").text, "1")
		spec.eq(n:app(a, "/once").text, "1")
	end)

	spec.test("a require cycle fails with an error naming the files", { story = STORY, ac = 2 }, function(t)
		-- ...a require cycle fails with an error naming the files.
		local n, a = app(t)
		local text = n:app(a, "/cycle").text
		spec.ok(spec.contains(text, "loop") and spec.contains(text, "ca") and spec.contains(text, "cb"), text)
	end)

	spec.test("an app can change package.path", { story = STORY, ac = 3 }, function(t)
		-- An app can change `package.path`.
		local n, a = app(t)
		spec.eq(n:app(a, "/changed").data, "moved-found")
	end)

	spec.test("an operator's LUA_PATH sets the starting value", { story = STORY, ac = 3 }, function(t)
		-- ...and an operator's `LUA_PATH` sets the starting value.
		local n = t.fresh_node("spec-luapath", { env = { LUA_PATH = "extra/?.luau;;" } })
		n:deploy("lp", { ["main.luau"] = MAIN, ["extra/elsewhere.luau"] = 'return "extra-found"' }, { apis = HTTP })
		spec.startsWith(n:app("lp", "/path").data, "extra/?.luau;")
		spec.eq(n:app("lp", "/extra").data, "extra-found")
	end)

	spec.test("no special folder and no manifest key is needed or offered", { story = STORY, ac = 4 }, function(t)
		-- No special folder and no manifest key is needed or offered for modules: modules in any folder load, and a
		-- `modules`/`paths` key in the manifest changes nothing.
		local node = t.node()
		app(t)
		local b = node:unique("nokey")
		local files = {
			["main.luau"] = routed('if req.path == "/" then return require("anywhere.deep.mod") end', "local _ = 0"),
			["anywhere/deep/mod.luau"] = 'return "deep"',
			-- the manifest is built (as in Python) but is not part of the deployment
			["neocloud.json"] = manifest({ apis = HTTP, modules = { "lib" }, paths = { "lib/?.luau" }, package = { path = "lib/?.luau" } }),
		}
		local sent = {}
		for k, v in files do
			if k ~= "neocloud.json" then
				sent[k] = v
			end
		end
		spec.eq(node:post(`/api/apps/{b}/deployments`, { files = helpers.obj(sent), apis = HTTP, grant_declared = true }).status, 201)
		spec.eq(node:wait_app(b, function(r)
			return r.status == 200
		end).data, "deep")
	end)

	spec.test("files need no grant but can use only granted modules", { story = STORY, ac = 5 }, function(t)
		-- Files need no grant: they can use only the modules the app was granted.
		local n, a = app(t)
		spec.eq(n:app(a, "/util").data, "util", "a sibling file needs no grant")
		local got = n:app(a, "/ungranted").data
		spec.ok(spec.startswith(got, "false:") and spec.contains(got, `neocloud:kv isn't granted to {a}`), got)
	end)
end
