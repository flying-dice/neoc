--!nocheck
-- Story 014: Install native modules on a node.

local helpers = require("./helpers")
local native_mod = require("../harness/native")
local proc = require("../harness/proc")

local STORY = { "neocloud", "014" }
local HTTP, routed, json_app, echo_app, make_zip = helpers.HTTP, helpers.routed, helpers.json_app, helpers.echo_app, helpers.make_zip
local NATTY = routed(
	'if req.path == "/" then local h = require("hello_native") return h.greet("world") .. " " .. tostring(h.add(40, 2)) end',
	"local _ = 0"
)

local function http_plus(...: string): { string }
	local out = table.clone(HTTP)
	for _, m in { ... } do
		table.insert(out, m)
	end
	return out
end

return function(spec)
	spec.test("a library matching LUA_CPATH is offered and a broken one is logged and left out", { story = STORY, ac = 1 }, function(t)
		-- A library whose file name matches a template in the node's `LUA_CPATH` is offered as a native module after the node
		-- starts; one that fails to open or has the wrong ABI is logged and left out.
		local native_node = t.native_node()
		spec.eq(native_node:get("/api/platform").data.modules.native, { "hello_native" })
		local log = native_node:log()
		spec.ok(spec.contains(log, "broken") and spec.contains(log, "native module skipped"), string.sub(log, -800))
	end)

	spec.test("a library with a stale ABI is logged and left out", { story = STORY, ac = 1 }, function(t)
		-- ...one that has the wrong ABI is logged and left out.
		if not native_mod.supported() then
			t:skip("native modules are Linux and macOS only")
		end
		local bin, scratch = t.neocloud_bin(), t.scratch()
		local root = t:tmp()
		local libs = native_mod.nativeLibs(root)
		libs:build("stale", "stale-abi")
		local d = root .. "/modules"
		proc.mkdirp(d)
		proc.copy(libs:stale(), `{d}/hello_native.{native_mod.ext()}`)
		local n = helpers.Node.new(bin, scratch, "spec-stale", { native_modules = d })
		t:cleanup(function()
			n:stop()
		end)
		n:start()
		spec.eq(n:get("/api/platform").data.modules.native, {})
		local log = n:log()
		spec.ok(spec.contains(log, "native module skipped") and spec.contains(log, "hello_native"), string.sub(log, -800))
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

	spec.test("a native module is declared and granted like any other", { story = STORY, ac = 3 }, function(t)
		-- A native module is granted and declared like any other module; an app without the grant cannot load it by any path.
		local native_node = t.native_node()
		local app = native_node:unique("natty")
		local r = native_node:post(`/api/apps/{app}/deployments`, { files = { ["main.luau"] = NATTY }, apis = http_plus("hello_native"), grant = HTTP })
		spec.ok(r.status == 201 and spec.same(r.data.pending, { "hello_native" }), r)
		spec.ok(native_node:app(app).status >= 500, "not usable while pending")
		spec.eq(native_node:post(`/api/apps/{app}/grants/hello_native?by=cli`).status, 200)
		spec.ok(native_node:wait_app(app, function(x)
			return x.text == "hello, world 42"
		end))
		spec.eq(native_node:delete(`/api/apps/{app}/grants/hello_native`).status, 200)
		spec.ok(helpers.until_(function()
			return native_node:app(app).status >= 500
		end, 10))
		-- a grant for a library this node does not have is refused
		local bad = native_node:post(`/api/apps/{app}/grants/not_installed`)
		spec.ok(bad.status == 400 and spec.contains(bad.error, "isn't installed"), bad)
	end)

	spec.test("an app cannot reach a native module by reassigning cpath or loadlib", { story = STORY, ac = 3 }, function(t)
		-- ...an app without the grant cannot load it by any path (`package.cpath`, `package.loadlib`).
		local native_node = t.native_node()
		local ext = native_mod.ext()
		local modules = native_node.native_module_path
		local code = json_app(
			'tostring(by_cpath) .. ": " .. tostring(why_cpath) .. " | " .. tostring(loaded) .. ": " .. tostring(why_loadlib)',
			`package.cpath = {string.format("%q", `{modules}/?.{ext}`)}\nlocal by_cpath, why_cpath = pcall(require, "hello_native")\n`
				.. `local loaded, why_loadlib = package.loadlib({string.format("%q", `{modules}/hello_native.{ext}`)}, "luaopen_hello_native")`
		)
		local app = native_node:unique("sneak")
		spec.eq(native_node:deploy(app, { ["main.luau"] = code }, { apis = HTTP }).status, 201)
		local got = native_node:wait_app(app, function(r)
			return r.status == 200 and spec.startswith(r.text, "false")
		end)
		spec.ok(got ~= nil, native_node:app(app))
		spec.eq(spec.count(got.text, `isn't granted to {app}`), 2, got.text)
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
		spec.ok(r.status == 400 and spec.contains(r.error, "installed by the node operator"), r)
	end)

	spec.test(
		"the cluster lists each node's native modules so a missing one can be flagged",
		{ story = { "neocloud", "014" }, ac = 5, also = { { "neocloud", "029", 3 } } },
		function(t)
			-- The Cluster screen lists each node's native modules and flags a node missing one that others have (the view says
			-- which node has which, and a node without it shows an empty list).
			local native_node = t.native_node()
			t.fresh_node("spec-plain", { database_url = native_node:database() })
			local function listing(): { [string]: any }
				local out = {}
				for _, n in native_node:get("/api/cluster").data.nodes do
					out[n.name] = n.native
				end
				return out
			end
			spec.ok(
				helpers.until_(function()
					local l = listing()
					return l["spec-plain"] ~= nil and #l["spec-plain"] == 0 and l["spec-native"] ~= nil and spec.same(l["spec-native"], { "hello_native" })
				end, 20, 0.5),
				listing()
			)
		end
	)
end
