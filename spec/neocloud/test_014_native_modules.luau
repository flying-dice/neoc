--!nocheck
-- Story 014: Install native modules on a node, superseded by decision 040: a node no longer installs native modules from
-- its LUA_CPATH (NEOC-728), and no native module loads until an app carries its own in its .app.ntar (NEOC-768, not
-- covered here). `t.native_node()` is a node started with LUA_CPATH naming a folder that holds a built hello_native.

local helpers = require("./helpers")
local native_mod = require("../harness/native")
local proc = require("../harness/proc")

local STORY = { "neocloud", "014" }
local HTTP, json_app, echo_app, make_zip = helpers.HTTP, helpers.json_app, helpers.echo_app, helpers.make_zip

return function(spec)
	spec.test("a library on the node's LUA_CPATH is not offered and the node says LUA_CPATH is no longer read", { story = STORY, ac = 1 }, function(t)
		-- A library whose file name matches a template in the node's `LUA_CPATH` is not offered: the node offers no native
		-- module, and says once, as it starts, that `LUA_CPATH` is no longer read.
		local native_node = t.native_node()
		spec.eq(native_node:get("/api/platform").data.modules.native, {})
		local log = native_node:log()
		spec.ok(spec.contains(log, "LUA_CPATH is set but no longer read") and spec.contains(log, "NEOC-768"), string.sub(log, -800))
	end)

	spec.test("with LUA_CPATH unset the node has no native modules", { story = STORY, ac = 2 }, function(t)
		-- With `LUA_CPATH` unset the node has no native modules.
		local node = t.node()
		spec.eq(node:get("/api/platform").data.modules.native, {})
		for _, n in node:get("/api/cluster").data.nodes do
			if n.name == "spec-a" then
				spec.eq(n.native, {}, n)
			end
		end
	end)

	spec.test("an app loads no library on the node's LUA_CPATH by any path, and a native grant is refused", { story = STORY, ac = 3 }, function(t)
		-- An app loads no native library by any path (a bare name, a `package.cpath` of its own, `package.loadlib`), even
		-- one on the node's `LUA_CPATH`; a grant of a native module is refused, saying native modules wait for the app's
		-- `.app.ntar`.
		local native_node = t.native_node()
		local ext = native_mod.ext()
		local modules = native_node.native_module_path
		local code = json_app(
			'tostring(by_name) .. "|" .. tostring(by_cpath) .. "|" .. tostring(loaded)',
			`local by_name = pcall(require, "hello_native")\n`
				.. `package.cpath = {string.format("%q", `{modules}/?.{ext}`)}\nlocal by_cpath = pcall(require, "hello_native")\n`
				.. `local loaded = package.loadlib({string.format("%q", `{modules}/hello_native.{ext}`)}, "luaopen_hello_native")`
		)
		local app = native_node:unique("sneak")
		spec.eq(native_node:deploy(app, { ["main.luau"] = code }, { apis = HTTP }).status, 201)
		local got = native_node:wait_app(app, function(r)
			return r.status == 200
		end)
		spec.ok(got ~= nil and got.text == "false|false|nil", got or native_node:app(app))
		local refused = native_node:post(`/api/apps/{app}/grants/hello_native?by=cli`)
		spec.ok(refused.status == 400 and spec.contains(refused.error, "NEOC-768") and spec.contains(refused.error, "LUA_CPATH"), refused)
	end)

	spec.test("a native library inside an app package is refused", { story = STORY, ac = 4 }, function(t)
		-- A native library inside an app package is refused.
		local native_node, native_lib = t.native_node(), t.native_lib()
		local ext = native_mod.ext()
		local blob = proc.read(`{native_lib}/hello_native.{ext}`)
		local r = native_node:deploy_package(
			native_node:unique("carry"),
			make_zip({ ["main.luau"] = echo_app(), [`native/hello_native.{ext}`] = blob }),
			"application/zip",
			""
		)
		spec.ok(r.status == 400 and spec.contains(r.error, "carries none") and spec.contains(r.error, "NEOC-768"), r)
	end)

	spec.test("the cluster lists no native module on any node", { story = STORY, ac = 5 }, function(t)
		-- The Cluster screen lists each node's native modules: none, on a node whose `LUA_CPATH` names a library too.
		local native_node = t.native_node()
		local listed = {}
		spec.ok(
			helpers.until_(function()
				for _, n in native_node:get("/api/cluster").data.nodes do
					listed[n.name] = n.native
				end
				return listed["spec-native"] ~= nil
			end, 20, 0.5),
			listed
		)
		for name, native in listed do
			spec.eq(native, {}, name)
		end
	end)
end
